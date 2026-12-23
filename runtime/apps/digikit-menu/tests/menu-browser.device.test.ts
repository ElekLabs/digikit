import { createHash } from 'node:crypto';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { moveCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { openDigikitMenu } from '@digi/regression/runtime/flows/menu.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { packageSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { packSynth } from '@digi/regression/runtime/packsynth.ts';
import type { HostName } from '@digi/dk-session';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the browser view on the real view stack and screen: it opens, the real components draw into the real canvas, a long name scrolls, YES reaches our key callback ahead of the stock list, NO closes it',
  modules: ['digikit/debug'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded as the debug switch that shows the BROWSER row and for the log events the test waits on; its own behaviour is not asserted here',
    },
  ],
});

/**
 * The MODULES browser view on the real firmware: SETTINGS > DIGIKIT > MODULES > RIGHT > BROWSER opens a full-screen view of our own (the debug module is loaded: the row is the debug switch).
 * Only the seams are here; what the host draws and decides is proven on the host (key-script stories `browser-*`, `panel-*`, `info-page-scenario-*` with pixel goldens, `runtime/core/menu-list` unit tests,
 * `browser_view.rs`): panel open and close, the INFO rows, the LOAD or UNLOAD word, scrolling, the scrolling name. Why each step needs the device:
 * - the view opens over the stock list and is given back (log events VIEW_OPENED and VIEW_CLOSED): only the firmware's view stack shows it;
 * - a cursor key changes the frame: the host component draws into the real canvas of the device (one frame change; the host goldens say what the pixels are);
 * - LEFT then YES and NO reach the panel, not the stock list under the view (the menu's own TICK byte stays): firmware key routing;
 * - YES reaches our callback ahead of the stock list (TICK flips): firmware key routing;
 * - INFO on a module of the card runs the menu's real fact gathering (module header, scan, fit rule: `info_gather`, `browser_info`), which needs the card and the loader: the page draws a frame of its
 *   own and NO gives the list back without a fault. The fact texts are not read here: the formatting and the facts over a fake card are host-tested through the same C (`runtime/platform/ui/host/tests/browser_view.rs`, INFO over the view; `menu.rs`, `info_page_shows_the_module`, the stock page on `info_gather`).
 *
 * Two code-only modules are on the card next to the debug module, one with a name wider than the tall block.
 */
const LONG = 'a-module-with-a-long-name';
const SHORT = 'b-short';

async function expectMenuBrowser(rt: TestRuntime): Promise<void> {
  const { session, dk } = rt;
  const device = session.options.device;
  const artifacts = liveArtifacts(session, 'menu-browser');
  const files = await Promise.all(
    [LONG, SHORT].map((k) => packSynth(device, { name: `live/${k}`, pad: 64 }, artifacts, `${k}.dkm`)),
  );
  await installModules(
    dk,
    [
      { id: `live/${LONG}`, artifact: files[0]! },
      { id: `live/${SHORT}`, artifact: files[1]! },
      { id: DEBUG_MODULE, artifact: moduleArtifact(device, DEBUG_MODULE) },
    ],
    { device, session },
  );
  const plan = await prepareRuntimePlan(session, artifacts, []);
  const peek = async (symbol: string) =>
    (await session.client.memPeek(await packageSymbol(session, plan, `MENU_${symbol}` as HostName)))! >>> 0;
  await rt.listen();
  const frameKey = async () => createHash('md5').update(await session.frameBytes()).digest('hex');
  /** A key that changes the frame: ends when the frame is another one. */
  const tapFrame = async (key: string, what: string) => {
    const before = await frameKey();
    await rt.ui.tap(key, { until: { state: frameKey, done: (now: string) => now !== before, what } });
  };

  // SETTINGS > DIGIKIT > MODULES (the fourth row): the rows are read when the list has them
  await openDigikitMenu(rt);
  await moveCursor(rt, 3);
  await rt.ui.tap('YES', { until: { state: () => peek('LOAD_N'), done: (n: number) => n === 3, what: 'MODULES rows' } });
  // the side panel of the first row: its last row is BROWSER (only with the debug module loaded)
  await rt.ui.tap('RIGHT', { until: { state: () => peek('PANEL_N'), done: (n: number) => n >= 3, what: 'the side panel has rows' } });
  const rows = await peek('PANEL_N');
  // the panel is not the stock menu's own cursor: each DOWN ends on the frame it changes
  for (let i = 1; i < rows; i++) await tapFrame('DOWN', 'the panel cursor moved');
  await rt.ui.tap('YES', { until: { event: 'VIEW_OPENED', match: (e) => (e.args[1]! | 0) === 0, withinMs: 10_000 } });

  // LEFT opens the panel over the view, and its keys are the panel's: YES opens SORT and NO steps back, none of them checks a module (the menu's own TICK byte stays); the second NO closes the panel and the view stays
  const ticks0 = await peek('TICK');
  await tapFrame('LEFT', 'the panel opened');
  await tapFrame('YES', 'YES opened the SORT page');
  await tapFrame('NO', 'NO went back one page');
  await tapFrame('NO', 'NO closed the panel');
  expect(await peek('TICK'), 'the panel took the keys: no module was checked').toBe(ticks0);

  // the cursor moves: the first module is the one first by name; DOWN puts the long name in the block
  const first = await frameKey();
  await tapFrame('DOWN', 'the cursor moved');
  expect(await frameKey(), 'a frame of its own for each cursor row').not.toBe(first);

  // INFO of the module under the cursor (RIGHT opens the actions, DOWN to INFO, YES): the real gathering runs and the page draws; NO gives the list back, and no check changed
  const listFrame = await frameKey();
  const beforeInfo = await peek('TICK');
  await tapFrame('RIGHT', 'the actions opened');
  await tapFrame('DOWN', 'the cursor moved to INFO');
  await tapFrame('YES', 'the INFO page opened');
  const infoFrame = await frameKey();
  await tapFrame('NO', 'NO closed the INFO page');
  expect(await frameKey(), 'the INFO page is a frame of its own').not.toBe(infoFrame);
  expect(await peek('TICK'), 'INFO checked nothing').toBe(beforeInfo);
  expect(infoFrame, 'INFO is not the list').not.toBe(listFrame);

  // YES checks the module under the cursor: the menu's own TICK byte flips, through our key callback, not the stock list's
  const ticks = await peek('TICK');
  await rt.ui.tap('YES', { until: { state: () => peek('TICK'), done: (now: number) => now !== ticks, what: 'YES flipped a check' } });
  const flipped = ((ticks ^ (await peek('TICK'))) >>> 0).toString(2).replace(/0/g, '').length;
  expect(flipped, 'one module changed').toBe(1);

  // NO closes the view and gives the stock list back
  await rt.ui.tap('NO', { until: { event: 'VIEW_CLOSED', withinMs: 10_000 } });
  await session.expectNoFault('menu browser');
}

runtimeTests('the MODULES browser view opens, moves, checks on YES and closes on NO (the seams)', expectMenuBrowser, { dsp: 'zero' });
