import path from 'node:path';
import { expect, test } from 'vitest';
import { addedFactorOf, compare } from '@digi/regression/runtime/pcm-files.ts';
import { pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { FX, SINE } from '@digi/regression/runtime/fixtures.ts';
import { stockPages } from '@digi/regression/runtime/fx-pages-ui.ts';
import { shot, selectSine } from '@digi/regression/runtime/fx-session.ts';
import { setAmount, trackNote } from '@digi/regression/runtime/fx-track-ui.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { trackRouteSuite } from './track-send-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'send cells of the Sound array, track DSP amounts and project saves written into firmware memory, and the stock FX pixels and PCM (the host cannot reach those raw addresses; route flags, the send limit and the saved send value are host-tested: services/fx/tests/builder.rs, table.rs, src/sends/tests.rs; the gain law is on the rig)',
  dsp: 'sharc',
  modules: ['test/dyn-fx-gain-both', 'test/sine', 'core/services/fx', 'core/services/machines'],
  aliases: { 'test/dyn-fx-gain-both-2': 'test/dyn-fx-gain-both', 'test/dyn-fx-gain-both-3': 'test/dyn-fx-gain-both' },
  sources: ['tools/patchkit/hook_ab.py'],
  incidental: [
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host the fixtures need; the machines service is not exercised here',
    },
  ],
  plusdrive: true,
});

// Track FX send page (setup: track-send-support.ts), PCM legs (the send knob words, pages and settings are the link leg in track-send-knobs.device.test.ts): one session per device runs the stock and master cases and the send knob PCM in this order after one base capture, so a boot and a plan are paid once.
// What the host proves (not repeated here): which effects get a send cell and the send limit (services/fx/tests/bound_table.rs, contract.rs), the template and
// send row words of the table (table.rs), the settings value of a send amount and the route byte (services/fx/src/sends/tests.rs), and the gain law of
// the send hook (runtime/platform/fx/tests/fx-send.rig.test.ts). The kit and lock legs are in track-send-kit.device.test.ts, the second send effect in second-send-effect.device.test.ts.

trackRouteSuite('route-pcm', { machines: [SINE], initial: 'machines', presets: ['machines', 'master', 'send'], base: true, dsp: 'sharc' /* PCM compares */ }, (t) => {
  const { context, triggerFrame, base, pcm, chain, amounts, capacity } = t;
  const boot = t.booter('machines');
  test('preserves stock pixels, stock PCM and master effects without a send amount', async () => {
    // stock FX pixels and PCM equal the image without the hook
    console.info('track FX leg:', 'stock FX pixels and PCM equal the image without the hook');
    {
      const { runtime, state } = await boot('stock', [SINE], 'machines');
      expect(state.results).toEqual([0]);
      // no effect is loaded, so the fx service is not on the card and the stock key list is untouched: there is no `DKRT_FXP_SEND_COUNT` to read
      await selectSine(runtime, context.profile);
      await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
      expect(await shot(runtime.session, context.artifacts, 'stock-fx1')).toBe(base.hash);
      await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
      expect(await stockPages(runtime, context.artifacts, 'stock-fx'), 'stock DEL/REV/CHO pixels').toEqual(base.pages);
      await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
      const file = path.join(context.artifacts, 'stock.wav');
      await trackNote(runtime, file, triggerFrame);
      await capacity(runtime, 0);
      await compare(base.pcm, file, 1, context.artifacts, 'stock-no-hook', true);
      await context.evidence(runtime, 'stock-audible', true);
    }

    // a master effect preserves the original FX pixels and has no send amount
    console.info('track FX leg:', 'a master effect preserves the original FX pixels and has no send amount');
    {
      const { runtime, state } = await boot('master', [SINE, FX], 'master');
      expect(state.results).toEqual([0, 0]);
      // the route flags of the effect row are host-tested (services/fx/tests/builder.rs `an_effect_without_routes_runs_on_the_master_only_...`)
      expect((await chain(runtime))[0]![0]).not.toBe(0xffffffff);
      await selectSine(runtime, context.profile);
      await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
      expect(await shot(runtime.session, context.artifacts, 'master-fx1')).toBe(base.hash);
      await capacity(runtime, 0);
    }
  });

  test('a send knob adds the effect to the sound with squared PCM gain', async () => {
    // dry input remains available as a separate send PCM control
    console.info('track FX leg:', 'dry input remains available as a separate send PCM control');
    {
      const { runtime } = await boot('dry', [SINE], 'machines');
      await selectSine(runtime, context.profile);
      const file = path.join(context.artifacts, 'dry.wav');
      await trackNote(runtime, file, triggerFrame);
      pcm.set('dry', file);
      await context.evidence(runtime, 'dry-audible', true);
    }

    // a send knob adds the effect to the sound with squared PCM gain
    console.info('track FX leg:', 'a send knob adds the effect to the sound with squared PCM gain');
    {
      const { runtime, state } = await boot('send', [SINE, FX], 'send');
      const { session } = runtime;
      const { profile, artifacts } = context;
      expect(state.results).toEqual([0, 0]);
      expect((await chain(runtime))[0]![0]).not.toBe(0xffffffff);
      await capacity(runtime, 1);
      await selectSine(runtime, profile);
      await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
      // the send page the hook adds is not the stock one (the knob words, pages and settings are the link leg in track-send-knobs.device.test.ts)
      expect(await shot(session, artifacts, 'send-page1')).not.toBe(base.hash);
      // the send knob is on page 2: one FX press from page 1 (a page change inside one view: wait until the firmware has taken the press)
      await runtime.ui.tap('FX', { until: { drained: true } });
      await setAmount(runtime, profile, 'ENC A', 0, 40);
      await runtime.ui.wait({ ms: 300, why: SETTLE });
      expect(await amounts(runtime)).toEqual([40, ...Array(15).fill(0)]);
      await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
      const file = path.join(artifacts, 'send.wav');
      await trackNote(runtime, file, (await pausedTrigger(session)).trigger);
      pcm.set('send', file);
      const result = { added_factor: addedFactorOf(pcm.get('dry')!, file) };
      record(artifacts, 'send-added-factor', result);
      // the exact law 0.5 * (amount / 127) squared is on the rig; the device shows that the send hook is on the real firmware and is audible
      const law = 0.5 * (40 / 127) ** 2;
      expect(result.added_factor).toBeGreaterThan(0);
      expect(result.added_factor / law).toBeGreaterThan(0.5);
      expect(result.added_factor / law).toBeLessThan(2);
      await context.evidence(runtime, 'send-audible', true);
    }
  });
});
