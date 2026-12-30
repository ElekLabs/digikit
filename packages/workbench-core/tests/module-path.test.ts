import assert from 'node:assert/strict';
import { test } from 'vitest';
import { DkError } from '@digi/dk-session';
import { modulePath } from '../src/modules/module-path.ts';

test('modulePath puts the module in its kind folder, the id with "-"', () => {
  assert.equal(modulePath('acme/sine', 'Machines'), 'modules/machine/acme-sine.dkm');
  assert.equal(modulePath('acme/sine', 'Services'), 'modules/tool/acme-sine.dkm');
  assert.equal(modulePath('acme/sine', 'Tools'), 'modules/tool/acme-sine.dkm');
  assert.equal(modulePath('acme/sine', 'Effects', 'mine'), 'modules/fx/mine.dkm');
});

test('modulePath refuses an id or a path that is too long', () => {
  assert.throws(() => modulePath('a/' + 'x'.repeat(40), 'Tools'), DkError);
  assert.throws(() => modulePath('a/b', 'LFO shapes', 'x'.repeat(40)), DkError);
});
