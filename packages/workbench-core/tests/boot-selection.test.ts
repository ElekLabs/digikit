import { expect, test } from 'vitest';
import type { DkSession, ModuleState } from '@digi/dk-session';
import { addToBootSelection } from '../src/transfer/boot-selection.ts';
import { liveReason } from '../src/transfer/live-ops.ts';

const state = (name: string, result: number): ModuleState => ({
  index: 0,
  name,
  state: 'ACTIVE',
  result,
  detail: [0, 0],
});

// A device that lists `listed` in MODULES after the boot and answers LOADS with `loads`.
const device = (listed: string[], loads: ModuleState[]) =>
  ({
    loadStates: async () => loads,
    list: async () => [],
    select: async () => {},
    info: async () => ({ runtime: 0x205, card_read_only: false }),
    restart: async () => {},
    waitForRestart: async () => listed.map((name) => ({ name })),
  }) as unknown as Pick<DkSession, 'loadStates' | 'list' | 'select' | 'info' | 'restart' | 'waitForRestart'>;

test('addToBootSelection: a module is missing by its LOADS result, whatever MODULES lists', async () => {
  // header names differ from file names: `Fancy Name` is the header of fancy.dkm, which loaded; bad.dkm is listed but its LOADS result is negative
  const s = device(['Fancy Name', 'bad'], [state('fancy.dkm', 0), state('bad.dkm', -73)]);
  const r = await addToBootSelection(s, ['modules/fancy.dkm', 'modules/bad.dkm'], { replace: true });
  expect(r.failed.map((f) => f.path)).toEqual(['modules/bad.dkm']);
  expect(r.failed[0]!.reason).not.toBe('');
  expect(r.loads.map((m) => m.name)).toEqual(['fancy.dkm', 'bad.dkm']);
  expect(r.modules.map((m) => m.name)).toEqual(['Fancy Name', 'bad']);
});

test('addToBootSelection: a file name that LOADS cuts is found by its LOADS result', async () => {
  // the file name has 28 characters, the LOADS name the first 27
  const path = 'modules/tool/em-a-module-of-28-letter.dkm';
  const cut = 'em-a-module-of-28-letter.dk';
  const loaded = await addToBootSelection(device([], [state(cut, 0)]), [path], { replace: true });
  expect(loaded.failed).toEqual([]);
  const refused = await addToBootSelection(device([], [state(cut, -73)]), [path], { replace: true });
  expect(refused.failed).toEqual([{ path, reason: liveReason(-73, undefined, []) }]);
});

test('addToBootSelection: a module with no LOADS entry is missing and says it is not in the selection', async () => {
  const r = await addToBootSelection(device([], []), ['modules/gone.dkm'], { replace: true });
  expect(r.failed).toEqual([{ path: 'modules/gone.dkm', reason: 'Not in the boot selection.' }]);
});

test('addToBootSelection: a failure stays in sight when two files share a cut name', async () => {
  const cut = 'em-a-module-of-28-letter.dk';
  const paths = ['modules/tool/em-a-module-of-28-letter.dkm', 'modules/tool/em-a-module-of-28-letter.dkm2'];
  const r = await addToBootSelection(device([], [state(cut, 0), state(cut, -73)]), paths, { replace: true });
  expect(r.failed.map((f) => f.path)).toEqual(paths);
});
