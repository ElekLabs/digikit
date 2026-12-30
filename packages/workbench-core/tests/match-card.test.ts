import assert from 'node:assert/strict';
import { test } from 'vitest';
import { matchCard, type CardFile } from '../src/modules/match-card.ts';

const pluck = { id: 'a/pluck', path: 'modules/machine/a-pluck.dkm' };
const file = (path: string, id: string): CardFile => ({ path, header: { id } });
const kinds = (files: CardFile[]) => [...matchCard(files, [pluck])].map(([path, m]) => [path, m.kind]);

test('a file is matched by its header id, in whatever folder it lies', () => {
  assert.deepEqual(kinds([file('modules/tool/x.dkm', 'a/pluck'), file(pluck.path, 'a/other')]), [
    ['modules/tool/x.dkm', 'module'],
    [pluck.path, 'notInLibrary'],
  ]);
});

test('an unread file, an unreadable one and one without an id claim nothing', () => {
  const files: CardFile[] = [
    { path: pluck.path, header: 'unread' },
    { path: 'modules/b.dkm', header: 'unreadable' },
    file('modules/c.dkm', ''),
  ];
  assert.deepEqual(
    kinds(files).map(([, kind]) => kind),
    ['unknown', 'unknown', 'unknown'],
  );
});

test('a module with no path matches by id and takes the first file', () => {
  const files = [file('modules/tool/x.dkm', 'a/old'), file('modules/fx/y.dkm', 'a/old')];
  assert.deepEqual(
    [...matchCard(files, [{ id: 'a/old' }])].map(([, m]) => m.kind),
    ['module', 'secondCopy'],
  );
});

test('of two files with one id, the one at the right path is the module, else the first', () => {
  assert.deepEqual(kinds([file('modules/tool/x.dkm', 'a/pluck'), file(pluck.path, 'a/pluck')]), [
    ['modules/tool/x.dkm', 'secondCopy'],
    [pluck.path, 'module'],
  ]);
  assert.deepEqual(kinds([file('modules/tool/x.dkm', 'a/pluck'), file('modules/fx/y.dkm', 'a/pluck')]), [
    ['modules/tool/x.dkm', 'module'],
    ['modules/fx/y.dkm', 'secondCopy'],
  ]);
});
