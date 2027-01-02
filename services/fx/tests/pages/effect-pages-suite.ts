import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { withWaitApi } from '@digi/regression/wait-api.ts';
import { type TestRuntime } from '@digi/test-support/device/test-runtime';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { word, type Device } from '@digi/test-support';
import { compare, pcmMetrics } from '@digi/regression/runtime/pcm-files.ts';
import { rows, FXR } from '@digi/regression/runtime/dsp-state.ts';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { GAIN, SINE, triggerFrame } from '@digi/regression/runtime/fixtures.ts';
import {
  inspectFxBoot,
  selectSine,
  shot,
  withPausedFxProtocol,
  withPreparedFxSession,
} from '@digi/regression/runtime/fx-session.ts';
import {
  bits,
  changed,
  cstring,
  masterEffectPage,
  expectNoPages,
  knobFloat,
  mainPage,
  openMasterPages,
  pageKit,
  pageState,
  stockPages,
  viewPages,
} from '@digi/regression/runtime/fx-pages-ui.ts';
import { trackNote } from '@digi/regression/runtime/fx-track-ui.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { expectRuntimeUi } from '@digi/regression/runtime/ready.ts';
import { symbolsOf } from '@digi/regression/runtime/service-symbols.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { emulatorDk } from '@digi/regression/runtime/waits.ts';

/** The longest silence inside a tail of the effect of these cards (`GAIN`): a gain keeps no samples. */
const LONGEST_GAP_FRAMES = 0;

const RT = rootsOf('rt-dynfx');
// The card of a leg: its machine modules (named by the leg), then the effect. `stock` selects the machines only, `effect` adds the effect.
const cardOf = (machines: readonly string[]) => {
  const files = (count: number) => Array.from({ length: count }, (_, i) => `modules/m${i}.dkm`);
  return {
    inventory: [...machines, GAIN],
    presets: {
      stock: { selection: files(machines.length) },
      effect: { selection: files(machines.length + 1) },
    },
  };
};

// Legs of one flow. `pages` asserts what the ColdFire and the firmware show (the page list, the strings, the kit and row words, the stock pixels and
// the removal) on the link responder; the PCM legs assert the one thing only the DSP's audio shows here: stock FX audio unchanged by writes to the free kit
// indices, and with `removalPcm` also the stock audio after the effect is removed (equal to the stock capture, bit for bit from the onset; there is no DSP effect path left, so
// only the DSP's audio shows that the removal leaves the stock path alone). The gain law of the effect (checks a to e: default, knob, MIX 0, 0.5 and 1) is the SHARC rig's (tests/fixtures/modules/dyn-fx-gain/tests/dsp/law.dsp.ts).
// The device test files pick the legs and, through their records' `devices`, the halves that run them.
export interface Leg {
  readonly name: string;
  readonly dsp: 'link' | 'sharc';
  /** The machine modules on the card: `[SINE]` for a leg that measures the sound of a track, `[]` for one that reads firmware state only. */
  readonly machines: readonly string[];
  readonly removalPcm?: boolean;
}

export function effectPagesSuite({ legs, devices }: { legs: readonly Leg[]; devices?: readonly Device[] }): void {
for (const device of devices ?? DEVICES) {
  for (const leg of legs) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} effect pages${leg.dsp === 'sharc' ? `, ${leg.name}` : ''}`, () => {
    const audio = leg.dsp === 'sharc';
    const removalPcm = audio && leg.removalPcm === true;
    const { inventory, presets } = cardOf(leg.machines);
    const sine = leg.machines.includes(SINE);

    describe('image with the page hook', () => {
      const context = withPreparedFxSession(device, `FX pages stock/effect/deselect ${leg.name}`, {
        dsp: leg.dsp,
        image: {
          name: 'fxpage',
          modules: RT,
          inventory,
          symbols: [
            'DKRT_BOOT',
            'fx.rows',
            'params.fp0.index',
            'pf_table',
          ],
          policy: 'default',
        },
        initial: 'stock',
        presets,
        // The one PCM oracle (free indices) is relative and owns audibility; finite and safety evidence stays mandatory.
        requireAudible: false,
      });

      test(
        audio
          ? 'stock audio is unchanged by writes to the free kit indices'
          : 'preserves stock pixels/audio, maps page knobs, and removes the effect through SELECT/restart',
        async () => {
        const { fixture, plan, profile, artifacts, slots } = context;
        // `fxp_rows` and the other cells of the page hooks are the fx service file's (`symbolsOf`, bound after each boot by `inspectFxBoot`)
        const sym = (name: string) => symbolsOf(fixture.runtime, plan)(name);
        const inspect = async (runtime: TestRuntime, tag: string, effect: boolean, afterEpoch?: number) => {
          const state = await inspectFxBoot(runtime, plan, effect ? [...leg.machines, GAIN] : [...leg.machines], artifacts, tag, undefined, {
            afterEpoch,
          });
          return state;
        };
        // both captures (the stock control and the one after the removal) start at the same constant frame, so their phase against the block grid is equal
        const note = async (runtime: TestRuntime, tag: string) => {
          const file = path.join(artifacts, `${tag}.wav`);
          record(artifacts, `${tag}-timing`, { triggerFrame: triggerFrame(device) });
          await trackNote(runtime, file, triggerFrame(device), LONGEST_GAP_FRAMES);
          return { file };
        };
        const rowWords = async (runtime: TestRuntime) => {
          const row = (await rows(runtime.session, plan, slots))[0]!;
          return [row[FXR.P0], row[FXR.MIX]];
        };

        const stock = fixture.runtime;
        await inspect(stock, 'stock-boot', false);
        if (!audio) await expectNoPages(stock, plan, false);
        if (sine) await selectSine(stock, profile);
        const indices = profile.fx.value_indices;
        const stockKit = pageKit(stock, profile);
        // the stock set is the reference for the pages after the effect is removed (that a card with no content module draws the untouched
        // firmware's pages is send/stock-parity.device.test.ts); FX1 of this card is the reference for the master effect
        const fx1 = async (runtime: TestRuntime, tag: string) => {
          const before = await runtime.session.frameHash();
          await runtime.ui.tap('FX', {
            until: { state: () => runtime.session.frameHash(), done: (now) => now !== before, what: 'the FX page is drawn' },
          });
          const hash = await shot(runtime.session, artifacts, tag);
          await mainPage(runtime);
          return hash;
        };
        const stockFx1 = audio ? '' : await fx1(stock, 'stock-fx1');
        const stockHashes = audio ? [] : await stockPages(stock, artifacts, 'stock');
        await mainPage(stock);
        const control = audio ? await note(stock, 'stock-control') : { file: '' };
        const quiet = await stockKit.snapshot();
        if (!audio) await stock.ui.wait({ ms: 300, why: SETTLE });
        const drift = changed(quiet, await stockKit.snapshot());
        const before = await stockKit.snapshot();
        for (const [n, index] of indices.entries()) await stockKit.poke(index, 0x1000 + 0x111 * n);
        await stock.ui.wait({ ms: 500, why: SETTLE });
        const after = await stockKit.snapshot();
        if (audio) {
          const poked = await note(stock, 'stock-poked');
          const unchanged = await pcmMetrics(control.file, poked.file, 1, artifacts, 'free-indices');
          expect(unchanged.rms_db).not.toBeNull();
          expect(Math.abs(unchanged.rms_db!)).toBeLessThan(0.2);
          expect(unchanged.shift).not.toBeNull();
          expect(Math.abs(unchanged.shift!)).toBeLessThanOrEqual(512);
          if (!removalPcm) return;
        }
        if (!audio) {
          expect(
            indices.map((index) => after[index]),
            'free value indices retain distinct writes',
          ).toEqual(indices.map((_, n) => 0x1000 + 0x111 * n));
          expect(changed(before, after).filter((index) => !indices.includes(index) && !drift.includes(index))).toEqual(
            [],
          );

        }
        // A clean effect card discards stock pokes; the fixture exports safety evidence first.
        const effect = await fixture.reload(context.baseline('effect'));
        await inspect(effect, 'effect-boot', true);
        if (sine) await selectSine(effect, profile);
        if (!audio) {
          const masterFx1 = await fx1(effect, 'effect-fx1');
          await openMasterPages(effect);
          const hashes: string[] = [];
          for (let page = 0; page < 6; page++) {
            if (page) await effect.ui.tap('DOWN', { until: { ms: 300, why: REDRAW } });
            hashes.push(await shot(effect.session, artifacts, `effect-page${page + 1}`));
          }
          expect(new Set(hashes).size, 'six distinct master FX pages').toBe(6);
          const listed = await viewPages(effect);
          record(artifacts, 'effect-page-lists', listed);
          expect(
            { sendPages: listed.send.length, fx1: masterFx1 },
            'a master effect is not under FUNC + FX and leaves the FX1 page',
          ).toEqual({ sendPages: 3, fx1: stockFx1 });
          expect(listed.master.slice(5)).toEqual([profile.fx.page_first]);
          const row = sym('fxp_rows');
          // the page row's codes and the knobs' parameter records are host-tested (services/fx/tests/contract.rs `a_loaded_effect_page_row_holds_its_codes_...`); the device shows the strings in firmware format
          const first = sym('params.fp0.index');
          expect(await cstring(effect.session, await word(effect.session, row))).toBe('GAN');
          expect(await cstring(effect.session, await word(effect.session, row + 4))).toBe('Test Gain');
          const param = (code: number) =>
            Promise.all(Array.from({ length: 15 }, (_, i) => word(effect.session, sym('pf_table') + 60 * code + 4 * i)));
          const gain = await param(first);
          const mix = await param(first + 7);
          expect(
            await Promise.all([gain[10]!, gain[12]!, mix[10]!, mix[12]!].map((at) => cstring(effect.session, at))),
          ).toEqual(['Gain', 'GAIN', 'Mix', 'MIX']);
          const kit = pageKit(effect, profile);
          expect([await kit.raw(0), await kit.raw(7)], 'live kit defaults').toEqual([0x3200, 0x7f00]);
          expect(await rowWords(effect), 'DSP row defaults').toEqual([bits(0.5), bits(1)]);
          await mainPage(effect);

          await masterEffectPage(effect);
          const quietEffect = await kit.snapshot();
          await effect.ui.wait({ ms: 300, why: SETTLE });
          const effectDrift = changed(quietEffect, await kit.snapshot());
          const beforeTurn = await kit.snapshot();
          const rawGain = await kit.setRaw('ENC A', 0, 0x6400);
          const moved = changed(beforeTurn, await kit.snapshot());
          const own = profile.fx.value_indices[0]!;
          expect(moved, 'GAIN changes its own kit index').toContain(own);
          expect(
            moved.filter((index) => index !== own && !effectDrift.includes(index)),
            'no stock parameter changed',
          ).toEqual([]);
          await shot(effect.session, artifacts, 'effect-page6-gain-turned');
          const gainValue = knobFloat(rawGain);
          expect(await rowWords(effect), 'float32 GAIN conversion leaves MIX at one').toEqual([bits(gainValue), bits(1)]);
          await mainPage(effect);

          await masterEffectPage(effect);
          const rawMix = await kit.setRaw('LEVEL', 7, 0x4000);
          await shot(effect.session, artifacts, 'effect-page6-mix-turned');
          const mixValue = Math.fround(Math.fround(rawMix) / Math.fround(32512));
          expect(await rowWords(effect), 'float32 MIX normalization preserves GAIN').toEqual([
            bits(gainValue),
            bits(mixValue),
          ]);
          await mainPage(effect);

          await masterEffectPage(effect);
          await kit.minimum('LEVEL');
          expect(await kit.raw(7)).toBe(0);
          expect((await rowWords(effect))[1]).toBe(0);
          await shot(effect.session, artifacts, 'effect-page6-mix-zero');
          await mainPage(effect);

          await masterEffectPage(effect);
          await kit.maximum('LEVEL', 7);
          expect(await kit.raw(7)).toBe(0x7f00);
          expect((await rowWords(effect))[1]).toBe(bits(1));
          await mainPage(effect);
          const transferred = await pageState(effect, plan);
          record(artifacts, 'effect-transferred', transferred);
          expect(transferred.errors).toBe(0);
          expect(transferred.sent).toBeGreaterThanOrEqual(4);
          expect([transferred.current[0], transferred.current[7]]).toEqual([transferred.dsp[0], transferred.dsp[7]]);

        }
        // Real guest SELECT/restart retains writes from the effect boot.
        await context.evidence(effect, 'effect-before-deselect');
        await withPausedFxProtocol(effect, (dk) => dk.select(presets.stock.selection));
        const epoch = (await effect.session.status()).epoch;
        expect(typeof epoch).toBe('number');
        await rpc(effect.session, 'run.mode', { mode: 'free' });
        await effect.dk.restart();
        effect.dk.cancelPending();
        const dk = emulatorDk(effect.session);
        const reboot = withWaitApi({ session: effect.session, dk, close: effect.close });
        try {
          await expectRuntimeUi(effect.session, plan, artifacts, { afterEpoch: Number(epoch) });
          await effect.session.client.guardSet(context.baseline('effect').guard);
          await inspect(reboot, 'gone-boot', false, Number(epoch));
          if (!audio) await expectNoPages(reboot, plan, false);
          if (sine) await selectSine(reboot, profile);
          if (!audio) {
            expect(await stockPages(reboot, artifacts, 'gone'), 'stock pixels after effect removal').toEqual(
              stockHashes,
            );
          }
          await mainPage(reboot);
          if (audio) {
            const gone = await note(reboot, 'gone');
            await compare(control.file, gone.file, 1, artifacts, 'gone', true);
          }
          await context.evidence(reboot, 'gone');
        } finally {
          dk.cancelPending();
        }
        },
      );
    });
  });
  }
}
}
