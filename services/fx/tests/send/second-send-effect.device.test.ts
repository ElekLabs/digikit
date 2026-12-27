import { expect, test } from 'vitest';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { DEVICES } from '@digi/regression/runtime/devices.ts';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { FX } from '@digi/regression/runtime/fixtures.ts';
import { setAmount } from '@digi/regression/runtime/fx-track-ui.ts';
import { trackRouteSuite } from './track-send-support.ts';

// Track FX send page (setup: track-send-support.ts), the second send effect on the second send cell. What the host proves is listed in send-pcm.device.test.ts.
// Only on a device with a second send cell (`send_slots`).
const devices = DEVICES.filter((device) => deviceProfile(device).limits.send_slots >= 2);

trackRouteSuite('route-send2', { machines: [], initial: 'send2', presets: ['send2'], devices, dsp: 'link' }, (t) => {
  const { context, amounts, capacity } = t;
  const boot = t.booter('send2');
  test('the second send effect reaches its own send-cell row word', async () => {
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
