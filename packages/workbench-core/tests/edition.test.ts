// The edition's module lists: per kind, cut to the modules that support the device.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { createEdition, type EditionKind } from '../src/edition/edition.ts';

const supports = (id: string, device: string): boolean => !(id === 'digikit/remote' && device === 'st');

test('the developer edition defaults to debug and remote and recommends none; the user edition lists none', () => {
  const dev = createEdition(
    () => 'developer',
    () => true,
  );
  assert.deepEqual(dev.defaultModules('dt2'), ['digikit/debug', 'digikit/remote']);
  assert.deepEqual(dev.recommendedModules('dt2'), []);
  assert.equal(dev.listsRepoModules, true);
  const user = createEdition(
    () => 'user',
    () => true,
  );
  assert.deepEqual(user.defaultModules('dt2'), []);
  assert.deepEqual(user.recommendedModules('dt2'), []);
  assert.equal(user.listsRepoModules, false);
});

test('each list is cut to the modules that support the device', () => {
  const dev = createEdition(() => 'developer', supports);
  assert.deepEqual(dev.defaultModules('st'), ['digikit/debug']);
  assert.deepEqual(dev.defaultModules('dn2'), ['digikit/debug', 'digikit/remote']);
});

test('the kind is read at each call: an app learns it from the host after it starts', () => {
  let kind: EditionKind = 'user';
  const e = createEdition(
    () => kind,
    () => true,
  );
  assert.deepEqual(e.defaultModules('dt2'), []);
  kind = 'developer';
  assert.equal(e.kind, 'developer');
  assert.deepEqual(e.defaultModules('dt2'), ['digikit/debug', 'digikit/remote']);
});
