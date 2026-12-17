// The host contract of the project menu flows (`tests/regression/runtime/project-menus.ts`): the slot validation of `loadProject` and the stall allowance around a save. The flows
// themselves (keys, views, the menu cursor, the project service's events) end on the firmware's own state and are left to the device check of this group (docs/TESTING.md "Helper contracts").
import { expect, test } from 'vitest';
import { loadProject, withSaveStall } from './project-menus.ts';
import type { Rt } from './panel-waits.ts';

test('LOAD PROJECT refuses a slot or a current slot that the saved list does not hold, before any key', async () => {
  const keys: string[] = [];
  const rt = { ui: { tap: async (k: string) => void keys.push(k) } } as unknown as Rt & { views: never };
  await expect(loadProject(rt, 4, { from: 0, saved: [0, 3] })).rejects.toThrow(
    'slots 0 and 4 must be in the saved list 0,3',
  );
  await expect(loadProject(rt, 3, { from: 1, saved: [0, 3] })).rejects.toThrow('must be in the saved list');
  expect(keys).toEqual([]);
});

const fakeSession = (stallMs?: number) => {
  const calls: number[] = [];
  return {
    calls,
    session: { options: { stallMs }, client: { watchdogConfig: async (n: number) => void calls.push(n) } } as never,
  };
};

test('a save raises the stall limit for the save and restores it, also when the save fails', async () => {
  const { calls, session } = fakeSession();
  await withSaveStall(session, async () => {});
  expect(calls).toEqual([4000, 1000]);
  await expect(
    withSaveStall(session, async () => {
      throw new Error('save failed');
    }),
  ).rejects.toThrow('save failed');
  expect(calls).toEqual([4000, 1000, 4000, 1000]);
});

test('a save leaves the stall limit alone when it is off or already above the save stall', async () => {
  for (const stallMs of [0, 5000]) {
    const { calls, session } = fakeSession(stallMs);
    await withSaveStall(session, async () => {});
    expect(calls).toEqual([]);
  }
});
