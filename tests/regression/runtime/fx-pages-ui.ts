import { encoder, word, wordBase } from '@digi/test-support';
import { type Session } from '@digi/test-support/device';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { REDRAW, SETTLE, type Rt } from './panel-waits.ts';
import { shot, type FxProfile } from './fx-session.ts';
import { halfword, pokeHalfword } from './fx-track-ui.ts';
import { stackChanged } from './ui.ts';
import { panelLedIndex, portAnchorAddress } from './device-data.ts';
import { FIRMWARE } from './devices.ts';
import { type RuntimePlan } from './runtime-plan.ts';
import { hasServiceSymbols, symbolsOf } from './service-symbols.ts';

export const bits = (value: number) => {
  const bytes = Buffer.alloc(4);
  bytes.writeFloatLE(value);
  return bytes.readUInt32LE();
};
export const knobFloat = (raw: number) =>
  Math.fround(Math.fround(1.27) * Math.fround(Math.fround(raw) / Math.fround(32512)));

/** The original FXPAGE fast-event bursts, including their 100 ms trailing settle. */
async function burst(rt: Rt, enc: string, detents: number, events: number) {
  for (let event = 0; event < events; event++) {
    await rt.session.client.inputTurn(encoder(enc), detents);
    await rt.ui.wait({ ms: 2, why: 'fast encoder events: the legacy burst spacing' });
  }
  await rt.ui.wait({ ms: 100, why: 'trailing settle after an encoder burst' });
  await rt.session.expectNoFault(`FX page burst ${enc}`);
}

export function pageKit(rt: Rt, profile: FxProfile, row = 0) {
  const { session } = rt;
  const fx = profile.fx;
  const address = async (index: number) => (await word(session, fx.kit_ptr)) + fx.array_off + 2 * index;
  const raw = async (knob: number) => halfword(session, await address(fx.value_indices[row * 8 + knob]!));
  return {
    raw,
    async snapshot() {
      const base = await address(0);
      return Promise.all(
        Array.from({ length: Math.floor(fx.tail_off / 2) }, (_, i) => halfword(session, base + 2 * i)),
      );
    },
    async poke(index: number, value: number) {
      await pokeHalfword(session, await address(index), value);
    },
    async setRaw(enc: string, knob: number, target: number) {
      for (let attempt = 0; attempt < 120; attempt++) {
        const error = target - (await raw(knob));
        if (Math.abs(error) <= 0x200) {
          await rt.ui.wait({ ms: 60, why: SETTLE });
          return raw(knob);
        }
        // Near the target one detent is smaller than the +-0x200 window; three fast events overshoot it.
        if (Math.abs(error) < 0x1000) await burst(rt, enc, Math.sign(error), 1);
        else await burst(rt, enc, error > 0 ? 8 : -8, 20);
      }
      throw new Error(`turning ${enc}: value ${await raw(knob)}, wanted ${target}`);
    },
    async minimum(enc: string) {
      await burst(rt, enc, -8, 80);
      await rt.ui.wait({ ms: 60, why: SETTLE });
    },
    async maximum(enc: string, knob: number) {
      for (let attempt = 0; attempt < 6; attempt++) {
        await burst(rt, enc, 8, 80);
        await rt.ui.wait({ ms: 60, why: SETTLE });
        if ((await raw(knob)) === 0x7f00) return;
      }
    },
  };
}

export async function openPages(rt: Rt) {
  await rt.ui.tap('FX', { until: { ms: 400, why: REDRAW }, held: 'FUNC' });
}

export async function mainPage(rt: Rt) {
  await rt.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
}

/** The value of a panel LED that is not lit (devices/*-leds.toml `[value]`). */
const LED_OFF = 0x01;

/** Back to a track page. NO does not leave the master view, and FUNC+MOD on it steps to its next page, so a flow that opens it at page 0 again leaves it first. */
export async function leaveMasterPages(rt: Rt) {
  const at = 2 * panelLedIndex(rt.session.options.device, 'SRC');
  await rt.ui.tap('SRC', {
    until: {
      state: async () => Number.parseInt((await rt.session.leds()).leds.slice(at, at + 2), 16),
      done: (led) => led !== LED_OFF,
      what: 'the SRC page key is lit',
    },
  });
}

export async function openMasterPages(rt: Rt) {
  await rt.ui.tap('MOD', { until: { stack: stackChanged, what: 'the master view opens' }, held: 'FUNC' });
}

const VIEW_FIELDS = { key: 0x124, send: 0x13c, master: 0x144 } as const;
export type EffectView = keyof typeof VIEW_FIELDS;

async function viewAt(rt: Pick<TestRuntime, 'session'>, view: EffectView) {
  const device = rt.session.options.device;
  const main = await word(rt.session, portAnchorAddress(device, FIRMWARE[device], 'cf.view.value.main_screen'));
  return word(rt.session, main + VIEW_FIELDS[view]);
}

/** DOWN until the open `view` shows its page at `index` (the view's own index word). */
export async function pageDown(rt: Rt, view: EffectView, index: number) {
  const at = (await viewAt(rt, view)) + 0x90;
  for (let next = 1; next <= index; next++)
    await rt.ui.tap('DOWN', {
      until: {
        state: () => word(rt.session, at),
        done: (shown: number) => shown === next,
        withinMs: 5000,
        what: `the ${view} view shows page ${next}`,
      },
    });
}

/** The knob page of the k-th master effect: after the five stock pages of FUNC+MOD. */
export async function masterEffectPage(rt: Rt, k = 0) {
  await openMasterPages(rt);
  await pageDown(rt, 'master', 5 + k);
}

/** The page numbers the three effect views of the main screen list now (the firmware's `ParameterPageView` vectors). */
export async function viewPages(rt: Pick<TestRuntime, 'session'>) {
  const { session } = rt;
  const list = async (name: EffectView) => {
    const view = await viewAt(rt, name);
    const begin = await word(session, view + 0x7c);
    const end = await word(session, view + 0x80);
    return Promise.all(Array.from({ length: (end - begin) / 4 }, (_, i) => word(session, begin + 4 * i)));
  };
  return { key: await list('key'), send: await list('send'), master: await list('master') };
}

export async function stockPages(rt: Rt, artifacts: string, tag: string) {
  await openPages(rt);
  const hashes: string[] = [];
  for (const name of ['del', 'rev', 'cho']) {
    if (hashes.length) await rt.ui.tap('DOWN', { until: { ms: 300, why: REDRAW } });
    hashes.push(await shot(rt.session, artifacts, `${tag}-${name}`));
  }
  return hashes;
}

/** Byte offsets in `DKRT_FX_COUNTS`, the block the fx service keeps for these tests (services/fx/src/image/counts.rs). */
export const FX_COUNTS = {
  /** Knob values the link confirmed, live writes it failed, kit arrays given the defaults. */
  sent: 0,
  errors: 4,
  seeds: 8,
  /** Sound arrays given the stored send amounts back. */
  restores: 12,
  /** Effect row 0: eight words of the values in force, then eight of the values the DSP has taken. */
  values: 16,
  taken: 48,
  /** Four bytes, one for each effect row: the module record + 1 whose effect has the page (0: none). Last, so that the number of rows moves no other field. */
  owner: 80,
} as const;

export async function pageState(runtime: Pick<TestRuntime, 'session'>, plan: RuntimePlan) {
  const sym = symbolsOf(runtime, plan);
  const base = sym('DKRT_FX_COUNTS');
  const words = async (offset: number, count: number) =>
    Promise.all(Array.from({ length: count }, (_, i) => word(runtime.session, base + offset + 4 * i)));
  const owner = Buffer.alloc(4);
  owner.writeUInt32BE(await word(runtime.session, base + FX_COUNTS.owner));
  return {
    owner: [...owner],
    sent: await word(runtime.session, base + FX_COUNTS.sent),
    errors: await word(runtime.session, base + FX_COUNTS.errors),
    current: await words(FX_COUNTS.values, 8),
    dsp: await words(FX_COUNTS.taken, 8),
  };
}

export async function expectNoPages(
  runtime: Pick<TestRuntime, 'session'>,
  plan: RuntimePlan,
  serviceExpected: boolean,
) {
  // a boot without an effect has no fx service file: the page state is the service's, so the service must be absent and there is no page list to read
  if (!serviceExpected) {
    expect(hasServiceSymbols(runtime), 'no fx service file is loaded').toBe(false);
    return;
  }
  const state = await pageState(runtime, plan);
  const pages = await viewPages(runtime);
  expect([pages.key.length, pages.send.length, pages.master.length], 'stock page lists').toEqual([1, 3, 5]);
  expect(state.owner, 'no page is owned').toEqual([0, 0, 0, 0]);
}

export function changed(before: number[], after: number[]) {
  return before.flatMap((value, i) => (value === after[i] ? [] : [i]));
}

/** CF strings need not be word aligned. Read up to the first NUL using mapped words. */
export async function cstring(session: Session, address: number) {
  const bytes: number[] = [];
  for (let i = 0; i < 256; i++) {
    const at = address + i;
    const byte = ((await word(session, wordBase(at))) >>> (8 * (3 - (at % 4)))) & 0xff;
    if (!byte) return Buffer.from(bytes).toString('latin1');
    bytes.push(byte);
  }
  throw new Error(`unterminated FX page string at ${address.toString(16)}`);
}
