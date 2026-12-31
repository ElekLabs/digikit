// What the card says after an update that stopped anywhere, and the moves that follow (packages/workbench-core/src/firmware/update-state.ts).
import { expect, test } from 'vitest';
import {
  cleanupMoves,
  hasWayBack,
  keepMoves,
  RECORD_PATH,
  STAGED_PACKAGE,
  swapMoves,
  unkeepMoves,
  updateState,
  wayBackMoves,
  type Begun,
  type Running,
} from '../src/firmware/update-state.ts';
import { withRetry } from '../src/runtime/activate-system-package.ts';

const LIVE = 'digikit/system.dksp';
const OLD = 'digikit/update-old/system.dksp';
const ASIDE = 'digikit/update-new/system.dksp';
const FILE = 'services/a.dks';
const OLD_FILE = 'digikit/update-old/services/a.dks';
const BEGUN: Begun = { from: 'old', to: 'new', files: [FILE] };
const card = (files: Record<string, string>) => new Map(Object.entries(files));
const runs = (hash?: string): Running => ({ support: true, hash });
const none: Running = { support: false };

test.each([
  ['no record', undefined, { [LIVE]: 'old' }, runs('old'), 'none', false],
  ['the new package runs', BEGUN, { [LIVE]: 'new', [OLD]: 'old' }, runs('new'), 'complete', true],
  ['stopped before the swap', BEGUN, { [LIVE]: 'old', [OLD_FILE]: 'f' }, runs('old'), 'pending', true],
  ['stopped before the swap, old package without a hash', BEGUN, { [LIVE]: 'old' }, runs(), 'pending', true],
  ['stopped between the two renames', BEGUN, { [OLD]: 'old', [ASIDE]: 'new' }, none, 'pending', true],
  ['swapped, not restarted', BEGUN, { [LIVE]: 'new', [OLD]: 'old' }, runs(), 'pending', true],
  ['the new package did not start', BEGUN, { [LIVE]: 'new', [OLD]: 'old' }, none, 'pending', true],
  ['another target, cut before its swap', BEGUN, { [LIVE]: 'newer', [OLD]: 'old' }, none, 'pending', true],
  ['another package was installed and runs', BEGUN, { [LIVE]: 'third', [OLD]: 'old' }, runs('third'), 'stale', true],
  ['another package, nothing kept', BEGUN, { [LIVE]: 'third' }, none, 'stale', false],
] as const)('%s', (_, begun, files, running, state, back) => {
  expect(updateState(begun, card(files), running)).toBe(state);
  expect(begun ? hasWayBack(begun, card(files)) : false).toBe(back);
});

test('the old files are kept once, and go back when they were not replaced', () => {
  expect(keepMoves([FILE, 'modules/new.dkm'], card({ [FILE]: 'f' }))).toEqual([{ rename: FILE, to: OLD_FILE }]);
  expect(keepMoves([FILE], card({ [FILE]: 'g', [OLD_FILE]: 'f' }))).toEqual([]);
  expect(unkeepMoves(BEGUN, card({ [OLD_FILE]: 'f' }))).toEqual([{ rename: OLD_FILE, to: FILE }]);
  expect(unkeepMoves(BEGUN, card({ [FILE]: 'g', [OLD_FILE]: 'f' }))).toEqual([]);
});

test.each([
  ['the old package is kept', BEGUN, { [LIVE]: 'old' }, [{ rename: LIVE, to: OLD }]],
  ['it is kept already', BEGUN, { [LIVE]: 'newer', [OLD]: 'old' }, [{ delete: LIVE }]],
  ['cut after the first rename', BEGUN, { [OLD]: 'old' }, []],
  ['no record', undefined, { [LIVE]: 'broken' }, [{ delete: LIVE }]],
] as const)('swap: %s', (_, begun, files, before) => {
  expect(swapMoves(begun, card(files))).toEqual([...before, { rename: STAGED_PACKAGE, to: LIVE }]);
});

test('the way back: the package first, then each file on its own', () => {
  const after = card({ [LIVE]: 'new', [OLD]: 'old', [FILE]: 'g', [OLD_FILE]: 'f' });
  expect(wayBackMoves(BEGUN, after)).toEqual({
    package: [
      { rename: LIVE, to: ASIDE },
      { rename: OLD, to: LIVE },
    ],
    files: [
      {
        path: FILE,
        moves: [
          { rename: FILE, to: 'digikit/update-new/services/a.dks' },
          { rename: OLD_FILE, to: FILE },
        ],
      },
    ],
  });
  // done, or not begun: nothing to move
  expect(wayBackMoves(BEGUN, card({ [LIVE]: 'old', [FILE]: 'f' }))).toEqual({ package: [], files: [] });
});

test('cleanup removes what is left, the record last', () => {
  const left = card({ [RECORD_PATH]: 'r', [LIVE]: 'new', [OLD]: 'old', [OLD_FILE]: 'f' });
  expect(cleanupMoves(left)).toEqual([{ delete: OLD }, { delete: OLD_FILE }, { delete: RECORD_PATH }]);
});

test.each([
  [
    ['put', 'verify', 'restart'],
    ['put', 'verify', 'retry', 'restart'],
  ],
  [
    ['retry', 'restart'],
    ['retry', 'restart'],
  ],
  [[], []],
] as const)('every restart has its RETRY before it: %j', (plan, steps) => {
  expect(withRetry(plan)).toEqual(steps);
});
