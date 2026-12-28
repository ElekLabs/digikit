import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from 'vitest';
import { HostDirectoryError } from '@digi/dk-session';
import { oledPng, readTopMenuItems, readViewStack, viewStackFacts, word } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import { openAbout, openDigikitMenu, openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { closeToMain } from '@digi/regression/runtime/menu-cursor.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { readSmallRing, RING_SYMBOLS, ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import { packageSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { stackChanged, stackKey } from '@digi/regression/runtime/ui.ts';

/**
 * The DIGIKIT menu is part of the system package (docs/plans/resident-core-and-system-package.md, RC2s-3). What only the firmware shows: core/ui's hook at the end of the real
 * SETTINGS rebuild asks the runtime for the package's rows, and the package's menu appears and opens on the real views; with no package the same hook has nothing to add and the
 * firmware goes on. The menu's structure (rows from the data, the selection, the pages) is host tested with a fake runtime: `runtime/apps/digikit-menu/tests/host/tests/menu_mechanism.rs` and
 * `menu.rs`; the hook, its null default and the table entries are `core/runtime:rust-tests` and `patchkit:rust-tests` (`syspkg.rs`, `menu_part`).
 * The first case reads where the menu's own state lies (`MENU_POPUPS` of the host directory, its count of dialogs) and the item count of the firmware's SETTINGS menu (the Menu object's item vector,
 * `readTopMenuItems`); the second boots with no package and reads the same count: the DIGIKIT row is the one item more of the first.
 *
 * The third case is the one proof of what every module's row does, over the fixture `test/menu-row`: a module's device test opens its page through the row but asserts only what is its own. The row's
 * text is not read here (the root is a view of our own): that it is the module's name is `core/runtime:test-assembly` (`menu_rows.rs`), that the view draws the registry's texts is
 * `runtime/apps/digikit-menu/tests/host/tests/root_view.rs`.
 */
const MAX_STACK = 32;

/** The number of items of the stock SETTINGS menu, with SETTINGS open and then closed again. */
async function settingsItems(rt: Rt): Promise<number> {
  const { session, ui } = rt;
  const facts = viewStackFacts(session.options.device);
  if (!facts) throw new Error('the device has no [ui] facts');
  const read = emulatorRead(session);
  const depth = async () => (await readViewStack(read, facts, MAX_STACK)).length;
  const below = await depth();
  await ui.tap('SETTINGS', { until: { state: depth, done: (n: number) => n > below, what: 'SETTINGS on the view stack' } });
  const items = await readTopMenuItems(read, facts);
  await ui.tap('NO', { until: { drained: true } });
  return items;
}

/** The count of the normal boot, for the core-only case that follows it in this file. */
let normalItems = 0;

/** `DkrtBootInfo.reason` SAFE_CORE_ONLY and `core_cause` CORE_MISSING (abi.toml). */
const SAFE_CORE_ONLY = 7;
const CORE_MISSING = 2;

/** The fixture with a row, and the row's text (its module name). */
const PAGE_MODULE = 'test/menu-row';
const PAGE_ROW = 'Menu row';

cardRigs('the DIGIKIT menu in the system package', { roots: [...RT, 'core/ui'], symbols: RING_SYMBOLS, dsp: 'zero' }, (rig) => {
  test('a normal boot has the menu in the package block and SETTINGS > DIGIKIT opens it', async () => {
    await rig.first();
    const rt = await rig.load('package-menu', { selection: [] });
    const { session, ui } = rt;
    const lo = await packageSymbol(session, rig.plan, 'PACKAGE_LO');
    const hi = await packageSymbol(session, rig.plan, 'PACKAGE_HI');
    const popups = await packageSymbol(session, rig.plan, 'MENU_POPUPS');
    expect(popups >= lo && popups < hi, 'the menu is a part of the package: its statics lie in the block the core placed it in').toBe(true);
    expect(await word(session, popups), 'the menu has said nothing yet').toBe(0);
    normalItems = await settingsItems(rt);
    expect(normalItems, 'SETTINGS has items').toBeGreaterThan(1);
    await openDigikitMenu(rt); // ends on the view the package's row opened
    await openAbout(rt); // the package's code opens a view of its own from the root
    // HEALTH and MEMORY read the runtime's real figures and pools: each opens over the root and NO gives the root back
    const view = (key: string, what: string) => ui.tap(key, { until: { stack: stackChanged, what } });
    for (const page of ['HEALTH', 'MEMORY']) {
      await view('NO', 'back on the root');
      await ui.tap('DOWN', { until: { drained: true } });
      await view('YES', `the ${page} page`);
    }
    await session.expectNoFault('SETTINGS > DIGIKIT opened from the package');
  });

  test('a core-only boot has no menu: the SETTINGS hook runs with no package and nothing of the package appears', async () => {
    const rt = await rig.boot(await rig.card({ selection: [], systemPackage: false }));
    expect(await rig.ready(true), 'no package on the card: the boot is core-only and loads nothing').toMatchObject({
      safe: 1,
      reason: SAFE_CORE_ONLY,
      coreCause: CORE_MISSING,
      loaded: 0,
    });
    const { session } = rt;
    await expect(packageSymbol(session, rig.plan, 'MENU_POPUPS'), 'no package, so no menu').rejects.toBeInstanceOf(HostDirectoryError);
    // the firmware rebuilds SETTINGS (the hook runs, finds no package and adds no row): the stock items only, one fewer than the normal boot's list that holds the DIGIKIT row
    expect(normalItems, 'the normal boot case ran first in this file').toBeGreaterThan(1);
    expect(await settingsItems(rt), 'no DIGIKIT row in the SETTINGS list of a core-only boot').toBe(normalItems - 1);
    await session.expectNoFault('SETTINGS rebuilt with no package');
    await expect(packageSymbol(session, rig.plan, 'MENU_POPUPS'), 'still no package').rejects.toBeInstanceOf(HostDirectoryError);
  });

  test("a module's row opens its page, NO closes it, it opens again, and UNLOAD takes the row away", async () => {
    const file = moduleStorePath(rig.device, PAGE_MODULE);
    const rt = await rig.load('package-menu-row', { modules: [PAGE_MODULE], selection: [file] });
    const { session, ui } = rt;
    expect((await bootInfo(session, rig.plan)).results.slice(0, 1), 'the module loads').toEqual([0]);
    const popups = await packageSymbol(session, rig.plan, 'MENU_POPUPS');
    const facts = viewStackFacts(rig.device);
    if (!facts) throw new Error('the device has no [ui] facts');

    await openDigikitRow(rt, PAGE_ROW, { moduleRows: [PAGE_ROW] });
    const root = await ui.stack();
    const events = await ringWatch(rt, rig.plan);
    for (const turn of ['first', 'second']) {
      await events.tap(ui, 'YES', 'VIEW_OPENED', (e) => (e.args[1]! | 0) === 0);
      expect((await ui.stack())[0]?.opaque, `the page is a full-screen view, the ${turn} time`).not.toBe(0);
      // NO was once seen to leave the view open (no event, the stack unchanged): a failure keeps what the firmware showed
      try {
        await events.tap(ui, 'NO', 'VIEW_CLOSED');
      } catch (error) {
        const frame = await session.client.framebufferGet({ data: true });
        const png = path.join(liveArtifacts(session, 'menu-row-no'), 'screen.png');
        fs.writeFileSync(png, oledPng(Buffer.from(frame.data_b64!, 'base64')));
        const stack = await readViewStack(emulatorRead(session), facts);
        console.log('NO left the view', JSON.stringify({ png, stack, ring: await readSmallRing(session, rig.plan) }));
        throw error;
      }
      await ui.wait({ stack: (now) => stackKey(now) === stackKey(root), what: `the DIGIKIT root is on top again, the ${turn} time` });
    }
    await closeToMain(rt);

    expect(await rig.usb(rt, (dk) => dk.unloadAndWait(file)), 'UNLOAD').toEqual({ result: 0, unloaded: true });
    // No state names the rows of the root. MODULES is the last fixed row and the cursor stops at the last row, so with the module's row gone one more DOWN stays on MODULES and YES opens a
    // view. With the row still there the cursor would be on it, and YES would open nothing (the module is not loaded).
    await openDigikitRow(rt, 'MODULES');
    const before = await ui.stack();
    await ui.tap('DOWN', { until: { drained: true } });
    await ui.tap('YES', { until: { stack: (now) => now.length === before.length + 1, what: 'MODULES, now the last row, opened its view' } });
    expect(await word(session, popups), 'no dialog: no row refused to open').toBe(0);
    await session.expectNoFault('a module row of DIGIKIT');
  });
});
