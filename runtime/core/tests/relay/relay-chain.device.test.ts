import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { cardPortTestFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { closeToMain, moveCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { stableFrameHash, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { relayCalls } from './relay-calls.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the firmware's UI task calls the relayed entry of panel_show: the rows of two services run in callback order, the first ends the chain, and a reload of the first keeps its place; and the job body of a project save at a BgWorker-task site reaches the row of a service across a reload (the park gate); the walk, the order and the cells are host and assembly tests",
  modules: [
    'digikit/debug',
    'test/relay-chain-user',
    'test/relay-chain-first',
    'test/relay-chain-second',
    'test/relay-task-user',
    'test/relay-task',
  ],
  incidental: [
    {
      module: 'digikit/debug',
      reason: 'loaded for its log channel (the relay rows log their calls); its own behaviour is not asserted here',
    },
  ],
});

/**
 * The relay's chain policy and callback order on the device, at a UI-task site (docs/plans/site-relay.md 3.12, finding 194 "Relay test sites"): the entry of `panel_show`
 * (`cf.menu.site.panel_show.entry`), which the firmware's UI task calls when focus moves between the list and the command panel of a popout list (MANAGE PROJECTS, RIGHT and LEFT). No shipped
 * module hooks it. Two fixture services have a row there: `relay-chain-first` (callback order 100) and `relay-chain-second` (200), both logging their call count (`MOD_LOG`). The first
 * ends the chain from its third call on. Only what the firmware shows is asserted: the order of the rows in the log, that the second does not run once the first ends the chain, that a reload
 * of the first keeps its place, and that the firmware still acts on the key (the screen changes) while the chain ends. The walk, the order and the cells are unit and assembly tests. A service has
 * no device path that stops it alone (a live job takes a module down and leaves the services up); the vacate is `pool.vacate` (unit tests) and the host assembly test. Waits are on emulated time.
 */
const SITE = 'cf.menu.site.panel_show.entry';
const USER = 'test/relay-chain-user';
const FIRST = 'relay-chain-first';
const STOP_FROM = 3;
/** SETTINGS, PROJECT, MANAGE PROJECTS (the third item of each list; the lists do not wrap and keep their cursor, so `moveCursor` goes to the row from wherever it stands). */
async function openManageProjects(rt: Rt): Promise<void> {
  await rt.ui.tap('SETTINGS', { until: { view: 'settings' } });
  await moveCursor(rt, 0);
  await rt.ui.tap('YES', { until: { view: 'project_menu' } });
  await moveCursor(rt, 2);
  await rt.ui.tap('YES', { until: { view: 'project_list' } });
}

/** Leave the menus: NO until the top view is the idle screen (the help bubble). */
const leaveMenus = (rt: Rt): Promise<void> => closeToMain(rt);

cardRigs('site relay: a chain at a UI-task site', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE)), dsp: 'zero', roots: RT, symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  /** The calls logged after `after`, once `enough` says the rows have run as often as the test needs (the log is the firmware's event). */
  const callsSince = (rt: TestRuntime, after: number, enough: (c: ReturnType<typeof relayCalls>) => boolean) =>
    pollEmulated(rt.session, async () => relayCalls('relay-', await h.usb(rt, (dk) => dk.readLog()), after), enough, { emulatedMs: 10_000, message: 'the rows of the relay did not run often enough' });

  /** The calls of the first service logged so far: every call of the site is a `MOD_LOG` row of it, the firmware's own event of the key that moved the focus. */
  const firstCalls = async (rt: TestRuntime) => relayCalls('relay-first', await h.usb(rt, (dk) => dk.readLog())).length;

  /** In the open list: `rounds` times RIGHT (the command panel takes the focus) and LEFT (the list takes it back). Each key moves focus through `panel_show` and ends on the call it logs. */
  async function moveFocus(rt: Rt & TestRuntime, rounds: number): Promise<void> {
    for (let i = 0; i < rounds * 2; i++) {
      const was = await firstCalls(rt);
      await rt.ui.tap(i % 2 === 0 ? 'RIGHT' : 'LEFT', {
        until: { state: () => firstCalls(rt), done: (n: number) => n > was, what: 'the site ran for the key (a relay-first row is logged)' },
      });
    }
  }

  test('the rows run in callback order, the first ends the chain, a reload of the first keeps its place, and the firmware still acts on the key', async () => {
    const ids = ['digikit/debug', USER];
    const rt = await h.load('relay-chain', { modules: [...ids, cardPortTestFile(h.device)], selection: ids.map((id) => moduleStorePath(h.device, id)) });
    const loaded = await bootInfo(rt.session, h.plan);
    expect(loaded.results.slice(0, 2), 'the debug module and the client load, so both relay services were loaded for their needs').toEqual([0, 0]);

    await openManageProjects(rt);
    await moveFocus(rt, 3);
    await leaveMenus(rt);
    const first = await callsSince(rt, -1, (c) => c.filter((x) => x.who.startsWith('relay-first')).length > STOP_FROM);
    const ofWho = (who: string) => first.filter((c) => c.who.startsWith(who));
    const [a, b] = [ofWho('relay-first'), ofWho('relay-second')];
    expect(a.map((c) => c.count), 'the first service counts every call of the site').toEqual(a.map((_, i) => i + 1));
    expect(a.length, 'the keys called the site often enough for the first to end the chain').toBeGreaterThan(STOP_FROM);
    expect(b.map((c) => c.count), 'the second runs only on the calls the first let through').toEqual(Array.from({ length: STOP_FROM - 1 }, (_, i) => i + 1));
    first.forEach((c, i) => {
      if (c.who.startsWith('relay-second')) expect(first[i - 1]!.who.startsWith('relay-first') && first[i - 1]!.count === c.count, 'the first runs before the second on the same call').toBe(true);
    });

    // the screen still changes with the key while the chain ends (the stock panel_show runs through the tail)
    await openManageProjects(rt);
    const before = await stableFrameHash(rt);
    const calls = await firstCalls(rt);
    await rt.ui.tap('RIGHT', { until: { state: () => firstCalls(rt), done: (n: number) => n > calls, what: 'the site ran for RIGHT' } });
    expect(await stableFrameHash(rt), 'RIGHT opens the command panel').not.toBe(before);
    // NO with the panel focused closes no view, so the list takes the focus back first
    await rt.ui.tap('LEFT', { until: { state: () => firstCalls(rt), done: (n: number) => n > calls + 1, what: 'the site ran for LEFT' } });
    await leaveMenus(rt);

    // a reload of the first service: it comes back in front of the second (callback order), not behind it
    const mark = Math.max(...(await callsSince(rt, -1, () => true)).map((c) => c.seq));
    expect(await h.usb(rt, (dk) => dk.reloadAndWait(servicePath(FIRST))), 'the reload of the first service ends').toEqual({ result: 0, unloaded: true });
    await openManageProjects(rt);
    await moveFocus(rt, 3);
    await leaveMenus(rt);
    const after = await callsSince(rt, mark, (c) => c.length >= 6);
    const names = after.map((c) => c.who.replace(/\0/g, ''));
    expect(names.slice(0, 5), 'after the reload the first is still ahead of the second on each call, and the first ends the chain again on its third call').toEqual([
      'relay-first',
      'relay-second',
      'relay-first',
      'relay-second',
      'relay-first',
    ]);
    expect(names.slice(5).every((n) => n === 'relay-first'), 'then only the first runs').toBe(true);
    await rt.session.expectNoFault('chain at the UI site');
  });
});
