// What the user reads before the way back (packages/workbench-core/src/firmware/way-back-warnings.ts).
import { describe, expect, test } from 'vitest';
import type { Begun } from '../src/firmware/update-state.ts';
import { offerNotice } from '../src/firmware/package-offer.ts';
import { allRead, wayBackWarnings } from '../src/firmware/way-back-warnings.ts';

const MODULE = 'modules/a.dkm';
const OLD_MODULE = { path: 'digikit/update-old/modules/a.dkm', size: 1, hash: 'f' };
const BEGUN: Begun = {
  to: 'new',
  core: 'core',
  files: { [MODULE]: { old: 'f', ours: ['g'], placed: 'g' } },
  left: { [MODULE]: 'g' },
};
const runs = { support: true, hash: 'new', core: 'core' };
const file = (path: string, hash: string, size = 1) => ({ path, hash, size });

describe('the way back says nothing', () => {
  test.each([
    ['right after the update', [file(MODULE, 'g'), OLD_MODULE]],
    ['with a project file of 16 KB', [file(MODULE, 'g'), OLD_MODULE, file('projects/001-A.dkp', 'p', 16 * 1024)]],
    ['with a large archive copy', [file(MODULE, 'g'), OLD_MODULE, file('projects/archive/001-A.dkp', 'p', 20_000)]],
  ])('%s', (_, entries) => {
    expect(wayBackWarnings(BEGUN, entries, runs)).toEqual([]);
  });

  test('about the entry of an empty folder', () => {
    const folder = { path: 'modules/tool', size: 0, hash: '0'.repeat(64) };
    expect(wayBackWarnings(BEGUN, [file(MODULE, 'g'), OLD_MODULE, folder], runs)).toEqual([]);
  });

  test('about a file of a card step that never ended', () => {
    const open: Begun = { ...BEGUN, left: undefined };
    expect(wayBackWarnings(open, [file(MODULE, 'g'), OLD_MODULE], runs)).toEqual([]);
  });

  test('about a flash when the record or the device does not name the core', () => {
    const entries = [file(MODULE, 'g'), OLD_MODULE];
    expect(wayBackWarnings({ ...BEGUN, core: undefined }, entries, { ...runs, core: 'other' })).toEqual([]);
    expect(wayBackWarnings(BEGUN, entries, { support: false })).toEqual([]);
  });
});

const KEPT = { ...BEGUN, complete: true as const };

test.each([
  [
    'a replaced module whose old file is kept',
    KEPT,
    [file(MODULE, 'mine'), OLD_MODULE],
    `Replaced since the update: ${MODULE}. The old file is put back. The file there now moves to digikit/saved/.`,
  ],
  [
    'a module installed since',
    KEPT,
    [file(MODULE, 'g'), OLD_MODULE, file('modules/mine.dkm', 'm')],
    'Added or replaced since the update: modules/mine.dkm. It stays, and it may not load on the old version.',
  ],
  ['a deleted module', KEPT, [OLD_MODULE], `No longer at its place since the update: ${MODULE}. It is not put back.`],
  [
    'a deleted module in a way back that has begun',
    { ...KEPT, back: true as const },
    [OLD_MODULE],
    `No longer at its place since the update: ${MODULE}. The old file is put back.`,
  ],
  ['a deleted file with no old one', KEPT, [], `No longer at its place since the update: ${MODULE}.`],
])('names %s', (_, begun, entries, line) => {
  expect(wayBackWarnings(begun, entries, runs)).toEqual([line]);
});

test('a new warning stops the way back again', () => {
  expect(allRead(['a'], ['a', 'b'])).toBe(true);
  expect(allRead(['a', 'c'], ['a', 'b'])).toBe(false);
});

test.each([
  ['nothing to offer', {}, undefined],
  [
    'a complete update',
    { back: true, complete: true as const },
    { quiet: true, kept: 'The old system package is on the card.' },
  ],
  ['an open one with old files', { remove: true }, { quiet: false, kept: 'The old files are still on the card.' }],
  ['a complete one and a newer package', { install: 'other' as const, complete: true as const }, { quiet: false }],
])('the page with %s', (_, offer, notice) => {
  const said = offerNotice(offer);
  expect(said ?? {}).toMatchObject(notice ?? {});
  expect(!said).toBe(!notice);
});

const MOVED = 'modules/tool/a.dkm';
const ONCE = { ...KEPT, moves: [{ from: MODULE, to: MOVED, hash: 'g' }] };

test.each([
  [
    'with an old file',
    [OLD_MODULE],
    `Moved since the update: ${MODULE} to ${MOVED}. The old file is put back at the new path.`,
  ],
  ['with no old file', [], `Moved since the update: ${MODULE} to ${MOVED}.`],
])('names a module that digikit moved, %s', (_, kept, line) => {
  expect(wayBackWarnings(ONCE, [file(MOVED, 'g'), ...kept], runs)).toEqual([line]);
});
