import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { cardPortTestFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { savePanelProject } from '@digi/regression/runtime/project-menus.ts';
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
 * The relay at a task-context site (docs/plans/site-relay.md 3.12 "Contexts", finding 194 "Relay test sites"): `cf.project.site.update_mirror.entry`, the entry of the BgWorker job body that
 * `Project::updateMirror` (DT2 `FUN_40041b1c`) enqueues. A panel project save runs the job; the fixture service `relay-task` counts and logs each call and answers Continue. Asserted, because only the
 * firmware shows it: the job reaches the row (the count advances after a save), the save still completes (the job runs through the tail; no fault), and the site works again after a reload of the service (the loader parks the BgWorker for it). A service has no device path that stops it alone (UNLOAD refuses a service path with E_FORMAT and a content module's unload leaves its services), so "no count while the site is empty" is the vacate unit test. The cells, the gate and the walk are unit and assembly tests. Waits are on emulated time.
 */
const SITE = 'cf.project.site.update_mirror.entry';
const SERVICE = 'relay-task';
const USER = 'test/relay-task-user';

cardRigs('site relay: a single row at a BgWorker-task site', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE)), dsp: 'zero', roots: RT, symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  const callsSince = (rt: TestRuntime, after: number, enough: (c: ReturnType<typeof relayCalls>) => boolean) =>
    pollEmulated(rt.session, async () => relayCalls('relay-task', await h.usb(rt, (dk) => dk.readLog()), after), enough, { emulatedMs: 20_000, message: 'the save job did not reach the row' });

  test('the BgWorker job reaches the row after a panel save, and again after a reload of the service', async () => {
    const ids = ['digikit/debug', USER];
    const rt = await h.load('relay-task', { modules: [...ids, cardPortTestFile(h.device)], selection: ids.map((id) => moduleStorePath(h.device, id)) });
    const loaded = await bootInfo(rt.session, h.plan);
    expect(loaded.results.slice(0, 2), 'the debug module and the client load, so the relay services were loaded for their needs').toEqual([0, 0]);

    await savePanelProject(rt);
    const first = await callsSince(rt, -1, (c) => c.length >= 1);
    expect(first.map((c) => c.count), 'the row counts each run of the job').toEqual(first.map((_, i) => first[0]!.count + i));

    // a reload of the service (the loader parks the BgWorker for the site) and another save: the row runs again
    const mark = Math.max(...(await callsSince(rt, -1, () => true)).map((c) => c.seq));
    expect(await h.usb(rt, (dk) => dk.reloadAndWait(servicePath(SERVICE))), 'the reload of the service ends').toEqual({ result: 0, unloaded: true });
    await savePanelProject(rt);
    await callsSince(rt, mark, (c) => c.length >= 1);
    await rt.session.expectNoFault('task site');
  });
});
