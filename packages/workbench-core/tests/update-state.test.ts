// The rules of the update without a flash (packages/workbench-core/src/firmware/update-state.ts): what is offered, and the moves on a listing.
import { describe, expect, test } from 'vitest';
import {
  beginRecord,
  choices,
  cleanupMoves,
  healMoves,
  isKept,
  reopenMoves,
  replaces,
  standing,
  keepStep,
  isComplete,
  didNotStart,
  placed,
  STAGED_PACKAGE,
  stageMoves,
  swapMoves,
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

// what runs and the card, then what is offered: the way back and the removal of the old files
test.each([
  ['the new package runs', runs('new'), { [LIVE]: 'new', [OLD]: 'old' }, true, true],
  ['stopped before the swap', runs('old'), { [LIVE]: 'old', [OLD_FILE]: 'f' }, true, false],
  ['stopped between the two renames', none, { [OLD]: 'old', [ASIDE]: 'new' }, true, false],
  ['swapped, not restarted', runs('old'), { [LIVE]: 'new', [OLD]: 'old' }, true, false],
  // a package of today says no hash: what runs is not known, so nothing is offered that would delete it
  ['swapped, not restarted, a package without a hash', runs(), { [LIVE]: 'new', [OLD]: 'old' }, true, false],
  ['the new package did not start', none, { [LIVE]: 'new', [OLD]: 'old' }, true, false],
  ['another package was installed and says so', runs('third'), { [LIVE]: 'third', [OLD]: 'old' }, true, true],
  ['the old package is gone', runs('third'), { [LIVE]: 'third' }, false, true],
] as const)('%s', (_, running, files, back, remove) => {
  expect(choices(BEGUN, card(files), running)).toMatchObject({ back, remove });
});

type Loads = Parameters<typeof isComplete>[3];
const allLoaded: Loads = async () => [{ result: 0 }];
const oneRefused: Loads = async () => [{ result: -73 }];
const stillLoading: Loads = async () => undefined;
test.each([
  ['the new package runs, all loaded', runs('new'), { [LIVE]: 'new' }, allLoaded, true],
  ['a module did not load', runs('new'), { [LIVE]: 'new' }, oneRefused, false],
  ['a module did not finish loading', runs('new'), { [LIVE]: 'new' }, stillLoading, false],
  ['a package without a hash runs', runs(), { [LIVE]: 'new' }, allLoaded, false],
  ['a way back stopped with the new package moved away', runs('new'), { [ASIDE]: 'new' }, allLoaded, false],
] as const)('the update is complete: %s', async (_, running, files, loads, may) => {
  expect(await isComplete(BEGUN, card(files), running, loads)).toBe(may);
});

test('a package did not start when its restart was asked, it lies there and none runs', () => {
  const tried = { ...BEGUN, tried: 'new' };
  expect(didNotStart(tried, card({ [LIVE]: 'new' }), none)).toBe(true);
  expect(didNotStart(tried, card({ [LIVE]: 'new' }), runs('old'))).toBe(false);
  expect(didNotStart(BEGUN, card({ [LIVE]: 'new' }), none)).toBe(false);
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
  expect(healMoves(undefined, card({ [OLD_FILE]: 'f', [OLD]: 'old', [LIVE]: 'new' }))).toEqual([
    { rename: OLD_FILE, to: FILE },
  ]);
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
  expect(stageMoves(BEGUN, 'new', files)).toEqual([{ rename: STAGED_PACKAGE, to: 'digikit/saved-2/system.dksp' }]);
  expect(stageMoves(BEGUN, 'new', card({ [STAGED_PACKAGE]: 'new' }))).toEqual([]);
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
  const kept = { [OLD_FILE]: 'f', [OLD]: 'old', [LIVE]: 'new' };
  const gone = [{ delete: OLD }, { delete: OLD_FILE }];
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

describe('a complete update', () => {
  const done: Begun = {
    to: 'new',
    complete: true,
    files: { [LIVE]: { old: 'old', ours: ['new'] }, 'modules/a.dkm': { old: 'f', ours: ['g'], placed: 'g' } },
  };
  const old = { [OLD]: 'old', 'digikit/update-old/modules/a.dkm': 'f' };

  test('keeps its old files until its way back has begun, whatever package lies on the card', () => {
    const copied = card({ [LIVE]: 'old', ...old });
    expect(isKept(done)).toBe(true);
    expect(choices(done, copied, runs('old')).complete).toBe(true);
    // another Workbench installed the old package: what the user deleted stays deleted
    expect(healMoves(done, copied)).toEqual([]);
    const begun: Begun = { ...done, back: true };
    expect(isKept(begun)).toBe(false);
    expect(choices(begun, copied, runs('old')).complete).toBe(false);
  });

  test('a deleted file stays deleted; in a way back that has begun it goes back', () => {
    const deleted = card({ [LIVE]: 'new', ...old });
    expect(healMoves(done, deleted)).toEqual([]);
    expect(reopenMoves(done, deleted)).toEqual([
      { rename: 'digikit/update-old/modules/a.dkm', to: 'digikit/saved/modules/a.dkm' },
    ]);
    expect(reopenMoves(done, deleted, () => false)).toEqual([]);
    const begun: Begun = { ...done, back: true };
    expect(healMoves(begun, deleted)).toEqual([{ rename: 'digikit/update-old/modules/a.dkm', to: 'modules/a.dkm' }]);
    expect(reopenMoves(begun, deleted)).toEqual([]);
  });

  test('the card files as they were left belong to one update', () => {
    const left = { 'modules/a.dkm': 'g' };
    const held: Begun = { ...done, left };
    expect(beginRecord(held, 'third', card({ [LIVE]: 'new', ...old }), none).left).toBeUndefined();
    const open: Begun = { ...held, complete: undefined };
    expect(beginRecord(open, 'third', card(old), none).left).toBeUndefined();
    expect(beginRecord(open, 'new', card(old), none).left).toEqual(left);
  });

  test('a later card step adds only what it wrote to the card files as they were left', () => {
    const first = wroteRecord(done, ['modules/a.dkm'], card({ 'modules/a.dkm': 'g', 'services/s.dks': 's' }));
    const again = wroteRecord(first, ['modules/a.dkm'], card({ 'modules/a.dkm': 'h', 'services/s.dks': 'mine' }));
    expect(again.left).toEqual({ 'modules/a.dkm': 'h', 'services/s.dks': 's' });
  });

  test.each([
    ['another package is brought', runs('new'), { [LIVE]: 'new' }, true],
    ['it brings the package that runs', runs('third'), { [LIVE]: 'third' }, false],
    ['no package runs, as after a flash', none, { [LIVE]: 'new' }, false],
    ['the running package is not the file on the card', runs('new'), { [LIVE]: 'copied' }, false],
  ])('a new update takes its place: %s', (_, running, files, yes) => {
    expect(replaces(done, 'third', card({ ...files, ...old }), running)).toBe(yes);
  });

  test('the new update keeps what runs, in the other folder, and holds the complete one', () => {
    const next = beginRecord(done, 'third', card({ [LIVE]: 'new', ...old }), runs('new'));
    expect(next).toMatchObject({ second: true, before: done, files: { [LIVE]: { old: 'new', ours: ['third'] } } });
    expect(keepStep(next, ['modules/a.dkm'], card({ 'modules/a.dkm': 'g', ...old })).moves).toEqual([
      { rename: 'modules/a.dkm', to: 'digikit/update-old-2/modules/a.dkm' },
    ]);
    // until it has kept a file or brought its package, it has changed nothing
    expect(standing(next, card({ [LIVE]: 'new', ...old }))).toBe(done);
    expect(standing(next, card({ [LIVE]: 'third', ...old }))).toBe(next);
    expect(standing(next, card({ [LIVE]: 'new', 'digikit/update-old-2/modules/a.dkm': 'g' }))).toBe(next);
  });

  test('without a package to keep, the complete record is opened again and its old package stays', () => {
    const open = beginRecord(done, 'third', card({ [LIVE]: 'new', ...old }), none);
    expect(open.complete).toBeUndefined();
    expect(open.files[LIVE]!.old).toBe('old');
  });
});
