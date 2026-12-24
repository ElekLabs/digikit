import { pollUntil, readTopMenuItems, readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moveCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';

/**
 * The project manager's screen on the device. The module's imports bind when it loads and its draw runs in the firmware's UI task, which only a boot shows; what the screen
 * shows in each state is pinned by the stories (sdk/stories/scenarios/project_manager.c). No SHARC (`dsp: 'zero'`: the module has no DSP part). Waits are on the events
 * core/ui logs for module screens (VIEW_OPENED, VIEW_CLOSED).
 */
const MODULE = 'digikit/project-manager';

cardRigs('project manager', { dsp: 'zero', devices: ['dn2'], symbols: CARD_SYMBOLS, initial: () => ({}), relaxFs: true }, (h) => {
  test('the PROJECT screen opens from SETTINGS and closes', async () => {
    const rt = await h.load('project-manager-screen', { modules: [MODULE], selection: [moduleStorePath(h.device, MODULE)] });
    const info = await bootInfo(rt.session, h.plan);
    expect(info.results.slice(0, 1), 'the module loads').toEqual([0]);
    const events = await ringWatch(rt, h.plan);
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const read = emulatorRead(rt.session);
    const top = async () => (await readViewStack(read, facts))[0];

    // SETTINGS > PROJECT: the module's row is the last one; the screen is a full-screen view of the module
    await rt.ui.tap('SETTINGS', { until: { view: 'settings' } });
    const settings = await top();
    await moveCursor(rt, (await readTopMenuItems(read, facts)) - 1);
    await events.tap(rt.ui, 'YES', 'VIEW_OPENED', (e) => (e.args[1]! | 0) === 0);
    expect((await top())?.opaque, 'the project screen is full screen').not.toBe(0);

    await events.tap(rt.ui, 'NO', 'VIEW_CLOSED');
    await pollUntil(rt.clock, top, (v) => v?.view === settings?.view, { withinMs: 20_000, intervalMs: 100, message: 'SETTINGS is not the top view again' });
    await rt.session.expectNoFault('project manager screen');
  });
});
