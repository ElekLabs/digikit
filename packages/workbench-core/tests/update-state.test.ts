// The rules of the update without a flash (packages/workbench-core/src/firmware/update-state.ts): what is offered, and the moves on a listing.
import { describe, expect, test } from 'vitest';
import {
  beginRecord,
  choices,
  cleanupMoves,
  healMoves,
  keepStep,
  placed,
  RECORD_PATH,
  STAGED_PACKAGE,
  stageMoves,
  swapMoves,
  updateState,
  wayBackMoves,
  wroteRecord,
  type Begun,
  type Running,
} from '../src/firmware/update-state.ts';
import { withRetry } from '../src/runtime/activate-system-package.ts';

const LIVE = 'digikit/system.dksp';
const OLD = 'digikit/update-old/system.dksp';
const ASIDE = 'digikit/update-new/system.dksp';
const FILE = 'services/a.dks';
const OLD_FILE = 'digikit/update-old/services/a.dks';
const BEGUN: Begun = {
  to: 'new',
  files: { [LIVE]: { old: 'old', ours: ['new'] }, [FILE]: { old: 'f', ours: ['g'] } },
};
const card = (files: Record<string, string>) => new Map(Object.entries(files));
const runs = (hash?: string): Running => ({ support: true, hash });
const none: Running = { support: false };

// what runs, the card, then the state with all loaded, and what is offered: the way back and the removal of the old files
test.each([
  ['the new package runs', runs('new'), { [LIVE]: 'new', [OLD]: 'old' }, 'complete', true, true],
  ['stopped before the swap', runs('old'), { [LIVE]: 'old', [OLD_FILE]: 'f' }, 'open', true, false],
  ['an old package without a hash runs', runs(), { [LIVE]: 'old' }, 'open', true, false],
  ['stopped between the two renames', none, { [OLD]: 'old', [ASIDE]: 'new' }, 'open', true, false],
  ['swapped, not restarted', runs('old'), { [LIVE]: 'new', [OLD]: 'old' }, 'open', true, false],
  ['the new package did not start', none, { [LIVE]: 'new', [OLD]: 'old' }, 'open', true, false],
  ['another package was installed and runs', runs('third'), { [LIVE]: 'third', [OLD]: 'old' }, 'open', true, true],
  ['an older one without a hash was installed', runs(), { [LIVE]: 'third', [OLD]: 'old' }, 'open', true, true],
  ['the old package is gone', runs('third'), { [LIVE]: 'third' }, 'open', false, true],
] as const)('%s', (_, running, files, state, back, remove) => {
  expect(updateState(BEGUN, running, true)).toBe(state);
  expect(updateState(BEGUN, running, false)).toBe('open');
  expect(choices(BEGUN, card(files), running)).toMatchObject({ back, remove });
});

test.each([
  ['the first update: what runs, not what lies there', undefined, { [LIVE]: 'copied' }, runs('old'), 'old'],
  ['a package without a hash: the file on the card', undefined, { [LIVE]: 'old' }, runs(), 'old'],
  ['nothing runs: no way back', undefined, { [LIVE]: 'broken' }, none, undefined],
  ['the old package stays while it is on the card', BEGUN, { [LIVE]: 'third', [OLD]: 'old' }, runs('third'), 'old'],
  ['when it is gone, what runs is the old one', BEGUN, { [LIVE]: 'third' }, runs('third'), 'third'],
] as const)('%s', (_, held, files, running, old) => {
  expect(beginRecord(held, 'newer', card(files), running).files[LIVE]!.old).toBe(old);
});

test('a kept file whose place is empty goes back', () => {
  expect(healMoves(card({ [OLD_FILE]: 'f', [OLD]: 'old', [LIVE]: 'new' }))).toEqual([{ rename: OLD_FILE, to: FILE }]);
});

describe('before the card files are written', () => {
  const fresh: Begun = { to: 'new', files: {} };
  test('each file is kept and recorded as the old one', () => {
    const step = keepStep(fresh, [FILE, 'modules/new.dkm'], card({ [FILE]: 'f' }));
    expect(step.moves).toEqual([{ rename: FILE, to: OLD_FILE }]);
    expect(step.begun.files[FILE]).toEqual({ old: 'f', ours: [] });
  });
  test('a file that an update wrote is written over; any other in the way is saved', () => {
    expect(keepStep(BEGUN, [FILE], card({ [FILE]: 'g', [OLD_FILE]: 'f' })).moves).toEqual([]);
    expect(keepStep(BEGUN, [FILE], card({ [FILE]: 'mine', [OLD_FILE]: 'f' })).moves).toEqual([
      { rename: FILE, to: 'digikit/saved/services/a.dks' },
    ]);
  });
  test('what the step wrote is ours, and stands in the place of the old file', () => {
    const written = wroteRecord(BEGUN, [FILE], card({ [FILE]: 'h', [LIVE]: 'old' }));
    expect(written.files[FILE]).toEqual({ old: 'f', ours: ['g', 'h'], placed: 'h' });
    expect(written.files[LIVE]).toEqual(BEGUN.files[LIVE]);
  });
});

test.each([
  ['the old package is kept', BEGUN, { [LIVE]: 'old' }, [{ rename: LIVE, to: OLD }]],
  ['the new one of an earlier run goes', BEGUN, { [LIVE]: 'new', [OLD]: 'old' }, [{ delete: LIVE }]],
  ['cut after the first rename', BEGUN, { [OLD]: 'old' }, []],
  ['another is saved', BEGUN, { [LIVE]: 'third', [OLD]: 'old' }, [{ rename: LIVE, to: 'digikit/saved/system.dksp' }]],
] as const)('swap: %s', (_, begun, files, before) => {
  expect(swapMoves(begun, card(files))).toEqual([...before, { rename: STAGED_PACKAGE, to: LIVE }]);
});

test('an unknown file on the staged path is saved under a free name', () => {
  const files = card({ [STAGED_PACKAGE]: 'x', 'digikit/saved/system.dksp': 'y' });
  expect(stageMoves(BEGUN, files)).toEqual([{ rename: STAGED_PACKAGE, to: 'digikit/saved-2/system.dksp' }]);
  expect(stageMoves(BEGUN, card({ [STAGED_PACKAGE]: 'new' }))).toEqual([]);
});

test('the way back: the package first, then each file on its own, a file of the user saved', () => {
  const after = card({ [LIVE]: 'new', [OLD]: 'old', [FILE]: 'mine', [OLD_FILE]: 'f' });
  expect(wayBackMoves(BEGUN, after)).toEqual({
    package: [
      { rename: LIVE, to: ASIDE },
      { rename: OLD, to: LIVE },
    ],
    files: [
      {
        path: FILE,
        moves: [
          { rename: FILE, to: 'digikit/saved/services/a.dks' },
          { rename: OLD_FILE, to: FILE },
        ],
      },
    ],
  });
  // done, or not begun: nothing to move
  expect(wayBackMoves(BEGUN, card({ [LIVE]: 'old', [FILE]: 'f' }))).toEqual({ package: [], files: [] });
});

describe('the removal of what is left', () => {
  const kept = { [RECORD_PATH]: 'r', [OLD_FILE]: 'f', [OLD]: 'old', [LIVE]: 'new' };
  const gone = [{ delete: OLD }, { delete: OLD_FILE }, { delete: RECORD_PATH }];
  test('old files go when the new ones are in their places, the package first', () => {
    expect(cleanupMoves(BEGUN, card({ ...kept, [FILE]: 'g' }))).toEqual(gone);
  });
  test('an old file without a new one in its place is saved', () => {
    expect(cleanupMoves(BEGUN, card(kept))[1]).toEqual({ rename: OLD_FILE, to: 'digikit/saved/services/a.dks' });
  });
  test('a file that the user keeps takes the place too', () => {
    const files = card({ ...kept, [FILE]: 'mine' });
    expect(cleanupMoves(placed(BEGUN, files), files)).toEqual(gone);
  });
  test('a file that the record does not know is saved', () => {
    const files = card({ [ASIDE]: 'stranger', [LIVE]: 'old' });
    expect(cleanupMoves(BEGUN, files)).toEqual([{ rename: ASIDE, to: 'digikit/saved/system.dksp' }]);
  });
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
