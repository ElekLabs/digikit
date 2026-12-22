import { createHash } from 'node:crypto';
import { expect } from 'vitest';
import { pollUntil } from '@digi/test-support';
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

/**
 * The MODULES browser view on the real firmware (docs/plans: digikit menu build plan, step 4: the sort and filter panel and the filter bar over the step 3 view): SETTINGS > DIGIKIT > MODULES > RIGHT > BROWSER opens a full-screen view of our own (the debug
 * module is loaded: the row is the debug switch), the left panel opens over it and takes its keys, the cursor moves, a long name scrolls, the right panel opens the module's INFO page, YES checks the module and NO closes the view. What only the firmware shows is the view on the
 * stock screen: that the view stack takes it and gives it back (the log events VIEW_OPENED and VIEW_CLOSED), that the real components draw into the real canvas (the frame changes with the
 * cursor and with the scrolling name) and that the key reaches our callback ahead of the stock list under it (YES flips the menu's own TICK byte). The decisions (which module the cursor is on, the
 * status words, the refusals, the blocks given back on every close) are unit tests (`runtime/platform/ui/host/tests/browser_view.rs`).
 *
 * Two code-only modules are on the card next to the debug module, one with a name wider than the tall block, which scrolls.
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

  // RIGHT opens the right panel (LOAD or UNLOAD, INFO) and YES on INFO opens the module's page over the list, which takes the keys until NO closes it; no module is checked on the way
  await tapFrame('RIGHT', 'the right panel opened');
  await tapFrame('DOWN', 'the cursor moved to INFO');
  await tapFrame('YES', 'the INFO page opened');
  await tapFrame('NO', 'NO closed the INFO page');
  expect(await peek('TICK'), 'the panel and the page took the keys: no module was checked').toBe(ticks0);

  // the cursor moves: the first module is the one first by name; DOWN puts the long name in the block
  const first = await frameKey();
  await tapFrame('DOWN', 'the cursor moved');
  expect(await frameKey(), 'a frame of its own for each cursor row').not.toBe(first);
  const still = await frameKey();
  // the long name scrolls by itself: the frame changes with no key
  await pollUntil(rt.clock, frameKey, (now) => now !== still, { withinMs: 30_000, message: 'the long name scrolls' });

  // YES checks the module under the cursor: the menu's own TICK byte flips, through our key callback, not the stock list's
  const ticks = await peek('TICK');
  await rt.ui.tap('YES', { until: { state: () => peek('TICK'), done: (now: number) => now !== ticks, what: 'YES flipped a check' } });
  const flipped = ((ticks ^ (await peek('TICK'))) >>> 0).toString(2).replace(/0/g, '').length;
  expect(flipped, 'one module changed').toBe(1);

  // NO closes the view and gives the stock list back
  await rt.ui.tap('NO', { until: { event: 'VIEW_CLOSED', withinMs: 10_000 } });
  await session.expectNoFault('menu browser');
}

runtimeTests('the MODULES browser view opens, moves, scrolls a long name, checks on YES and closes on NO', expectMenuBrowser, { dsp: 'zero' });
