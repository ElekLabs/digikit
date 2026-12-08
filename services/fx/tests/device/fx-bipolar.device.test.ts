import path from 'node:path';
import { encoder } from '@digi/test-support';
import { describe, expect, test } from 'vitest';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { captureNote, pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { compare } from '@digi/regression/runtime/pcm-files.ts';
import { rows } from '@digi/regression/runtime/dsp-state.ts';
import { SINE, triggerFrame } from '@digi/regression/runtime/fixtures.ts';
import { createFxKitUi } from '@digi/regression/runtime/fx-kit-ui.ts';
import { bits, mainPage, openPages, pageKit } from '@digi/regression/runtime/fx-pages-ui.ts';
import { inspectFxBoot, selectSine, shot, withPreparedFxSession } from '@digi/regression/runtime/fx-session.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
// The effect pages' reaction in the firmware's kit path for the signed knob of test/dyn-fx-gain-bipolar: the row words after a turn, the MIX endpoints, kit save and load, one PCM compare of the gain.
// The host proves the rest: the page row, the strings and the parameter records, the signed knob's raw range with its default in the middle (services/fx/tests/contract.rs), the send amounts (fx-track-route and fxsend/tests.rs), and the gain law of the bias and of MIX (the rig of
// tests/fixtures/modules/dyn-fx-gain-bipolar). The kit and project persistence of test/dyn-fx-gain is in fx-kit-persist.device.test.ts.

const BIPOLAR = 'test/dyn-fx-gain-bipolar';
const BIPOLAR_ROUTE = `fx/route/${BIPOLAR}`;
const biasFloat = (raw: number) => Math.fround(-64 + Math.fround(127 * Math.fround(raw / 32512)));
const gainOf = (bias: number) => Math.fround(1 + bias / 64);
const floatWord = (raw: number) => {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(raw);
  return bytes.readFloatLE();
};

// Two legs of one flow. `rows` asserts what the ColdFire wrote into the effect row (the SHIFT and MIX words, the kit round trip) and runs on the link responder;
// `pcm` asserts the sound the DSP renders and runs on the SHARC. Each leg runs the steps it needs to reach its assertions and asserts nothing of the other's.
const LEGS = [
  { name: 'row words', dsp: 'link' },
  { name: 'PCM', dsp: 'sharc' },
] as const;

for (const device of DEVICES)
  for (const leg of LEGS) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} FX contract, signed knob, ${leg.name}`, () => {
    const audio = leg.dsp === 'sharc';
    const context = withPreparedFxSession(device, `FX contract bipolar ${leg.name}`, {
      dsp: leg.dsp,
      image: {
        name: 'fx-bipolar',
        modules: ['core/runtime', 'core/rows', 'core/dyndsp', 'core/dynfx'],
        inventory: [SINE, BIPOLAR],
        symbols: ['DKRT_BOOT', 'fx.rows', 'params.fp0.index', 'pf_table'],
        // The kit library and the runtime settings are written, as in the route and kit tests.
        policy: 'fx-routes',
      },
      initial: 'dry',
      presets: {
        dry: { selection: ['modules/m0.dkm'] },
        // The fixture starts on the send route; the master is stored.
        master: { selection: ['modules/m0.dkm', 'modules/m1.dkm'], settings: [[BIPOLAR_ROUTE, '00']] },
      },
      // The dry amplitude and the relative PCM comparison below own audibility.
      requireAudible: false,
    });

    test(audio ? 'the gain of a turn of the signed knob reaches the PCM' : 'a turn of the signed knob reaches the row, MIX ends at its limits, and a kit round trip restores both', async () => {
      const { fixture, plan, profile, artifacts, slots } = context;
      let runtime = fixture.runtime;
      const pcm: Record<string, string> = {};
      const row = async () => (await rows(runtime.session, plan, slots))[0]!;
      const words = async () => {
        const r = await row();
        return [r[4], r[13]];
      };
      const boot = async (tag: string, names: string[], reload = true) => {
        if (reload) {
          const previous = runtime;
          runtime = await fixture.reload(context.baseline(tag));
          expect(runtime.session).toBe(previous.session);
          expect(runtime.epoch).toBeGreaterThan(previous.epoch);
          await expect(previous.dk.info()).rejects.toThrow();
        }
        const state = await inspectFxBoot(runtime, plan, names, artifacts, `${tag}-boot`);
        context.rememberEpoch(state.epoch);
        return state;
      };
      const sound = async (tag: string, initial = false) => {
        const { current, trigger: next } = await pausedTrigger(runtime.session);
        const trigger = initial ? triggerFrame(device) : next;
        record(artifacts, `${tag}-timing`, { currentFrame: current, triggerFrame: trigger });
        const file = path.join(artifacts, `${tag}.wav`);
        await captureNote(runtime.session, { file, trigger, tag: 'bipolar note', length: 1600 });
        pcm[tag] = file;
      };
      const noFault = async () => expect((await row())[17]).toBe(0);
      // The row words and the kit are firmware state: a knob change is waited for on them.
      const rowIs = (what: string, done: (r: number[]) => boolean) =>
        runtime.ui.wait({ state: row, done, withinMs: 5000, what });
      const NO_PAGE_STATE = 'no firmware word shows the FX page change (only the page list and its rows)';

      await boot('dry', [SINE], false);
      await selectSine(runtime, profile);
      await mainPage(runtime);
      if (audio) await sound('dry', true);

      // Master route: the signed values and the PCM.
      await boot('master', [SINE, BIPOLAR]);
      await selectSine(runtime, profile);
      await openPages(runtime);
      for (let i = 0; i < 3; i++) await runtime.ui.tap('DOWN', { until: { drained: true } });
      await runtime.ui.wait({ ms: 600, why: NO_PAGE_STATE });
      await shot(runtime.session, artifacts, 'gbp-page-default');
      const kit = pageKit(runtime, profile);
      const ui = createFxKitUi(runtime, plan, profile, artifacts);
      // the defaults the page seeds: BIAS 0 is raw 0x4000 in the middle of the range (host: the signed knob unit), and the row words follow
      if (!audio) {
        expect([await kit.raw(0), await kit.raw(7)]).toEqual([0x4000, 0x7f00]);
        expect(await words()).toEqual([0, bits(1)]);
      }
      await mainPage(runtime);

      // The MIX endpoints: approach, sixty fast events, settle.
      const endpoint = async (near: number, direction: number, target: number, tag: string) => {
        await ui.fxPage(3);
        await kit.setRaw('LEVEL', 7, near);
        for (let i = 0; i < 60; i++) {
          await bounded(() => runtime.session.client.inputTurn(encoder('LEVEL'), direction * 8));
          await runtime.ui.wait({ ms: 2, why: 'fast encoder events: the legacy burst spacing' });
        }
        await runtime.ui.wait({
          state: () => kit.raw(7),
          done: (v: number) => v === target,
          withinMs: 5000,
          what: 'the MIX knob is at its end',
        });
        expect(await kit.raw(7)).toBe(target);
        await rowIs('the MIX word at target', (r) => r[13] === (target ? bits(1) : 0));
        expect((await words())[1]).toBe(target ? bits(1) : 0);
        await shot(runtime.session, artifacts, tag);
      };
      const bias: Record<string, number> = {};
      const turn = async (raw: number, tag: string) => {
        await ui.fxPage(3);
        const got = await kit.setRaw('ENC A', 0, raw);
        const value = biasFloat(got);
        await rowIs('the SHIFT word follows the knob', (r) => r[4] === bits(value));
        await shot(runtime.session, artifacts, `gbp-page-bias-${tag}`);
        if (!audio) expect(await words()).toEqual([bits(value), bits(1)]);
        bias[tag] = value;
      };
      await turn(0x6800, 'up');
      await mainPage(runtime);
      if (audio) {
        await sound('c');
        // One end-to-end PCM compare is the boundary proof: the dry PCM of the first card, scaled by the gain of the float word that the row holds. The gain
        // law itself, the zero bias, MIX 0, 0.5 and 1, and other biases are proven on the SHARC rig (tests/fixtures/modules/dyn-fx-gain-bipolar/tests/rig).
        await compare(pcm.dry!, pcm.c!, gainOf(bias.up!), artifacts, 'bias-up');
        // the DSP's own fault word (row word 17): only the SHARC answers it; checked after the up turn, the down turn and the kit reload
        await noFault();
        await turn(0x1800, 'down');
        await mainPage(runtime);
        await noFault();
        await ui.saveKit(2, 'gbp');
        await ui.fxPage(3);
        await kit.setRaw('ENC A', 0, 0x6800);
        await mainPage(runtime);
        await ui.loadKit(2, 'gbp');
        await mainPage(runtime);
        await noFault();
        return;
      }
      // MIX bypass after a nonzero bias: a MIX that fails to bypass shows as gain.
      await endpoint(0x1000, -1, 0, 'gbp-page-mix-zero');
      await mainPage(runtime);
      await endpoint(0x7000, 1, 0x7f00, 'gbp-page-mix-top');
      await mainPage(runtime);
      await ui.fxPage(3);
      const halfRaw = await kit.setRaw('LEVEL', 7, 0x4000);
      await rowIs('the MIX word follows the knob', (r) => Math.abs(floatWord(r[13]!) - halfRaw / 0x7f00) < 1e-4);
      expect(Math.abs(floatWord((await row())[13]!) - halfRaw / 0x7f00)).toBeLessThan(1e-4);
      await mainPage(runtime);
      await endpoint(0x7000, 1, 0x7f00, 'gbp-page-mix-top-again');
      await mainPage(runtime);
      await turn(0x1800, 'down');
      await mainPage(runtime);
      const saved = [await kit.raw(0), await kit.raw(7)];
      await mainPage(runtime);
      await ui.saveKit(2, 'gbp');
      await ui.fxPage(3);
      await kit.setRaw('ENC A', 0, 0x6800);
      await mainPage(runtime);
      const upRaw = await kit.raw(0);
      const loaded = await ui.loadKit(2, 'gbp');
      record(artifacts, 'gbp-load-observations', loaded);
      expect([await kit.raw(0), await kit.raw(7)]).toEqual(saved);
      expect(upRaw).not.toBe(saved[0]);
      expect(await words()).toEqual([bits(bias.down!), bits(1)]);
      await ui.fxPage(3);
      await runtime.ui.wait({ ms: 300, why: NO_PAGE_STATE });
      await shot(runtime.session, artifacts, 'gbp-page-loaded');
      await mainPage(runtime);

    });
  });
}
