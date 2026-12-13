// The host contract of the project menu flows (`tests/regression/runtime/project-menus.ts`): the key order of save, load, manage, rename, copy, clear and the sweep of the machine
// list, the slot validation of `loadProject`, the stall allowance around a save and the fixed waits of the flows without the project service, over a fake daemon whose view stack
// changes on every tap. The waits on the project service's events (PROJECT_SAVED, PROJECT_LOADED) and the dialog that closes in the real firmware's view stack are left to the
// device check of this group (docs/TESTING.md "Helper contracts").
import { afterEach, expect, test } from 'vitest';
import { encoder, MS } from '@digi/test-support';
import {
  clearProject,
  copyPasteProject,
  loadPanelProject,
  loadProject,
  renameProject,
  savePanelProject,
  saveProjectAs,
  sweepMachineList,
} from '../runtime/project-menus.ts';
import { panelRig } from './panel-rig.ts';

let rig: Awaited<ReturnType<typeof panelRig>> | undefined;
afterEach(async () => {
  await rig?.close();
  rig = undefined;
});
const start = async (options?: { stallMs?: number }) => (rig = await panelRig({ stack: 'moving', options }));
const NO5 = ['NO', 'NO', 'NO', 'NO', 'NO'];

test('LOAD PROJECT opens its item, moves from the current slot to the wanted one in the saved list, loads and leaves the menus', async () => {
  const { rt, taps, keys, daemon } = await start();
  const at = daemon.elapsed;
  await loadProject(rt, 5, { from: 3, saved: [5, 0, 3] });
  expect(taps()).toEqual(keys('SETTINGS', 'YES', 'UP', 'UP', 'YES', 'DOWN', 'YES', ...NO5));
  expect(daemon.elapsed - at).toBeGreaterThanOrEqual(6000 * MS);
});

test('LOAD PROJECT refuses a slot or a current slot that the saved list does not hold, before any key', async () => {
  const { rt, taps } = await start();
  await expect(loadProject(rt, 4, { from: 0, saved: [0, 3] })).rejects.toThrow(
    'slots 0 and 4 must be in the saved list 0,3',
  );
  await expect(loadProject(rt, 3, { from: 1, saved: [0, 3] })).rejects.toThrow('must be in the saved list');
  expect(taps()).toEqual([]);
});

test('SAVE PROJECT AS goes to the item below LOAD, moves the cursor by the slot distance, names and saves, then leaves the menus', async () => {
  const { rt, taps, keys, daemon } = await start();
  const at = daemon.elapsed;
  await saveProjectAs(rt, 2, { from: 0 });
  expect(taps()).toEqual(keys('SETTINGS', 'YES', 'UP', 'UP', 'DOWN', 'YES', 'DOWN', 'DOWN', 'YES', 'YES', ...NO5));
  expect(daemon.elapsed - at).toBeGreaterThanOrEqual(3500 * MS);
  const up = taps().length;
  await saveProjectAs(rt, 1, { from: 3 });
  expect(taps().slice(up)).toEqual(
    keys('SETTINGS', 'YES', 'UP', 'UP', 'DOWN', 'YES', 'UP', 'UP', 'YES', 'YES', ...NO5),
  );
});

test('RENAME takes MANAGE PROJECTS, the slot, its command panel, command 2 and a random name, then closes the panel and leaves', async () => {
  const { rt, taps, keys } = await start();
  await renameProject(rt, 1);
  expect(taps()).toEqual(
    keys(
      'SETTINGS',
      'YES',
      'UP',
      'UP',
      'DOWN',
      'DOWN',
      'YES',
      'DOWN',
      'RIGHT',
      'DOWN',
      'DOWN',
      'YES',
      'SETTINGS',
      'YES',
      'LEFT',
      ...NO5,
    ),
  );
});

test('CLEAR takes command 0 of the slot and confirms it', async () => {
  const { rt, taps, keys } = await start();
  await clearProject(rt, 0);
  expect(taps()).toEqual(
    keys('SETTINGS', 'YES', 'UP', 'UP', 'DOWN', 'DOWN', 'YES', 'RIGHT', 'YES', 'YES', 'LEFT', ...NO5),
  );
});

test('COPY and PASTE hold FUNC for RECORD on the source and for STOP on the destination, then confirm', async () => {
  const { rt, presses, code } = await start();
  await copyPasteProject(rt, 1, 3);
  const tap = (k: string) => `tap:${code(k)}`;
  expect(presses()).toEqual([
    tap('SETTINGS'),
    tap('YES'),
    tap('UP'),
    tap('UP'),
    tap('DOWN'),
    tap('DOWN'),
    tap('YES'),
    tap('DOWN'),
    `down:${code('FUNC')}`,
    tap('RECORD'),
    `up:${code('FUNC')}`,
    tap('DOWN'),
    tap('DOWN'),
    `down:${code('FUNC')}`,
    tap('STOP'),
    `up:${code('FUNC')}`,
    tap('YES'),
    ...NO5.map(tap),
  ]);
});

test('a panel save raises the stall limit for the save and restores it, also when the save fails', async () => {
  const { rt, daemon, taps, keys } = await start();
  const at = daemon.elapsed;
  await savePanelProject(rt);
  expect(taps()).toEqual(keys('SETTINGS', 'YES', 'YES'));
  expect(daemon.of('watchdog.config').map((c) => c.params.stall_ms)).toEqual([4000, 1000]);
  expect(daemon.elapsed - at).toBeGreaterThanOrEqual(3500 * MS);
  daemon.errors.set('input.tap', { code: -1, message: 'panel failed' });
  await expect(savePanelProject(rt)).rejects.toThrow('panel failed');
  expect(daemon.of('watchdog.config').map((c) => c.params.stall_ms)).toEqual([4000, 1000, 4000, 1000]);
});

test('a panel save leaves the stall limit alone when it is off or already above the save stall', async () => {
  for (const stallMs of [0, 5000]) {
    const { rt, daemon } = await start({ stallMs });
    await savePanelProject(rt);
    expect(daemon.of('watchdog.config')).toEqual([]);
    await rig?.close();
  }
});

test('a panel load walks to PROJECT with eight UP presses, takes three YES, loads, and fails on a fault when it checks health', async () => {
  const { rt, taps, keys, daemon } = await start();
  await loadPanelProject(rt);
  expect(taps()).toEqual(keys('SETTINGS', ...Array(8).fill('UP'), 'YES', 'YES', 'YES', 'YES'));
  daemon.cfError = 'bus error';
  await expect(loadPanelProject(rt)).rejects.toThrow();
  await loadPanelProject(rt, { health: false });
});

test('the machine list sweep turns the three encoders of each machine page', async () => {
  const { rt, turns } = await start();
  await sweepMachineList(rt, 2);
  expect(turns()).toEqual(
    [0, 1].flatMap(() => [
      { encoder: encoder('ENC A'), detents: 5 },
      { encoder: encoder('ENC B'), detents: -3 },
      { encoder: encoder('ENC C'), detents: 4 },
    ]),
  );
});
