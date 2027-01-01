// What the user reads before the way back (packages/workbench-core/src/firmware/way-back-warnings.ts).
import { describe, expect, test } from 'vitest';
import type { Begun } from '../src/firmware/update-state.ts';
import { wayBackWarnings } from '../src/firmware/way-back-warnings.ts';

const MODULE = 'modules/a.dkm';
const OLD_MODULE = { path: 'digikit/update-old/modules/a.dkm', size: 1, hash: 'f' };
const BEGUN: Begun = {
  to: 'new',
  core: 'core',
  files: { [MODULE]: { old: 'f', ours: ['g'], placed: 'g' } },
};
const runs = { support: true, hash: 'new', core: 'core' };
const file = (path: string, hash: string, size = 1) => ({ path, hash, size });

describe('the way back says nothing', () => {
  test.each([
    ['right after the update', [file(MODULE, 'g'), OLD_MODULE]],
    ['with a project file of 16 KB', [file(MODULE, 'g'), OLD_MODULE, file('projects/001-A.dkp', 'p', 16 * 1024)]],
    ['with a large archive copy', [file('projects/archive/001-A.dkp', 'p', 20_000)]],
    ['with a module installed since', [file(MODULE, 'g'), OLD_MODULE, file('modules/mine.dkm', 'm')]],
  ])('%s', (_, entries) => {
    expect(wayBackWarnings(BEGUN, entries, runs)).toEqual([]);
  });

  test('about a file of a card step that never ended', () => {
    const open: Begun = { ...BEGUN, files: { [MODULE]: { old: 'f', ours: [] } } };
    expect(wayBackWarnings(open, [file(MODULE, 'g'), OLD_MODULE], runs)).toEqual([]);
  });

  test('about a flash when the record or the device does not name the core', () => {
    expect(wayBackWarnings({ ...BEGUN, core: undefined }, [], { ...runs, core: 'other' })).toEqual([]);
    expect(wayBackWarnings(BEGUN, [], { support: false })).toEqual([]);
  });
});

test('a module that the user updated since is named', () => {
  expect(wayBackWarnings(BEGUN, [file(MODULE, 'mine'), OLD_MODULE], runs)).toEqual([
    `Changed after the update: ${MODULE}. The old file goes back. The file there now moves to digikit/saved/.`,
  ]);
});
