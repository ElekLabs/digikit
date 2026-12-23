import { expect, test } from 'vitest';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { FX } from '@digi/regression/runtime/fixtures.ts';
import { setAmount } from '@digi/regression/runtime/fx-track-ui.ts';
import { trackRouteSuite } from './track-send-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'send cells of the Sound array, track DSP amounts and project saves written into firmware memory, and the stock FX pixels and PCM (the host cannot reach those raw addresses; route flags, the send limit and the saved send value are host-tested: services/fx/tests/builder.rs, table.rs, src/fxsend/tests.rs; the gain law is on the rig)',
  modules: ['test/dyn-fx-gain-both', 'core/services/fx'],
  aliases: { 'test/dyn-fx-gain-both-2': 'test/dyn-fx-gain-both', 'test/dyn-fx-gain-both-3': 'test/dyn-fx-gain-both' },
  sources: ['tools/patchkit/hook_ab.py'],
  plusdrive: true,
});

// Track FX send page (setup: track-send-support.ts), the second send effect on the second send cell. What the host proves is listed in track-send-pcm.device.test.ts.

trackRouteSuite('route-send2', { machines: [], initial: 'send2', presets: ['send2'], base: false, dsp: 'link' }, (t) => {
  const { context, amounts, capacity } = t;
  const boot = t.booter('send2');
  test('the second send effect reaches its own send-cell row word', async () => {
    if (context.sendSlots < 2) return;
    const { runtime, state } = await boot('send2', [FX, `${FX}-2`], 'send2');
    const { profile } = context;
    expect(state.results).toEqual([0, 0]);
    await capacity(runtime, 2);
    await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
    await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
    await setAmount(runtime, profile, 'ENC A', 0, 40);
    await setAmount(runtime, profile, 'ENC B', 0, 30, 1);
    await runtime.ui.wait({ ms: 300, why: SETTLE });
    expect((await amounts(runtime, 1))[0], 'the second send cell reaches the second row').toBe(30);
    expect((await amounts(runtime, 0))[0]).toBe(40);
  });
});
