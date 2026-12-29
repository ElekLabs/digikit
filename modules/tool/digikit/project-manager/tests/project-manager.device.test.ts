import { expect, test } from 'vitest';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';

/**
 * The project manager's screen on the device. The module's imports, the project service's included, bind when it loads, and its draw reads that service in the firmware's UI task: only a boot
 * shows both. What the screen shows in each state is pinned by the stories (sdk/stories/scenarios/project_manager.c); opening and closing a module's page from its DIGIKIT row is
 * runtime/apps/digikit-menu/tests/zero. No SHARC (`dsp: 'zero'`: the module has no DSP part).
 */
const MODULE = 'digikit/project-manager';

cardRigs('project manager', { dsp: 'zero', devices: ['dn2'], symbols: CARD_SYMBOLS, initial: () => ({}), relaxFs: true }, (h) => {
  test('the module loads with the project service and its PROJECT screen opens without a fault', async () => {
    const rt = await h.load('project-manager-screen', { modules: [MODULE], selection: [moduleStorePath(h.device, MODULE)] });
    const info = await bootInfo(rt.session, h.plan);
    expect(info.results.slice(0, 1), 'the module loads').toEqual([0]);

    // DIGIKIT > Project Manager. The fault check waits for the first picture after the menu's; what the screen draws is proven by its stories
    await openDigikitRow(rt, 'Project Manager', { moduleRows: ['Project Manager'] });
    const [root, menu] = [await rt.ui.stack(), await rt.session.frameHash()];
    await rt.ui.tap('YES', { until: { stack: (now) => now.length === root.length + 1, what: 'the screen opened' } });
    await rt.ui.wait({ state: () => rt.session.frameHash(), done: (now: string) => now !== menu, what: 'the picture of the menu is gone' });
    await rt.session.expectNoFault('project manager screen');
  });
});
