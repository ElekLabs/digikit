// The edition's module lists: per kind, cut to the modules that support the device.
import assert from 'node:assert/strict';
import { test, vi } from 'vitest';
import { createEdition } from '../src/edition/edition.ts';
import { HOST_EDITION_TIMEOUT_MS, editionFailureText, resolveEdition } from '../src/edition/host-edition.ts';

const supports = (id: string, device: string): boolean => !(id === 'digikit/remote' && device === 'st');

test('the developer edition defaults to debug and remote and recommends none; the user edition lists none', () => {
  const dev = createEdition('developer', () => true);
  assert.deepEqual(dev.defaultModules('dt2'), ['digikit/debug', 'digikit/remote']);
  assert.deepEqual(dev.recommendedModules('dt2'), []);
  assert.equal(dev.listsRepoModules, true);
  const user = createEdition('user', () => true);
  assert.deepEqual(user.defaultModules('dt2'), []);
  assert.deepEqual(user.recommendedModules('dt2'), []);
  assert.equal(user.listsRepoModules, false);
});

test('each list is cut to the modules that support the device', () => {
  const dev = createEdition('developer', supports);
  assert.deepEqual(dev.defaultModules('st'), ['digikit/debug']);
  assert.deepEqual(dev.defaultModules('dn2'), ['digikit/debug', 'digikit/remote']);
});

test('resolveEdition waits for the host: a boot started at startup sees the developer defaults', async () => {
  let answer!: (e: { kind: 'developer' | 'user' }) => void;
  const host = { edition: () => new Promise<{ kind: 'developer' | 'user' }>((r) => (answer = r)) };
  const pending = resolveEdition(host, () => true);
  // the app builds its boot only from the resolved value: nothing exists before the host answers
  answer({ kind: 'developer' });
  const { edition, failure } = await pending;
  assert.equal(failure, undefined);
  assert.deepEqual(edition.defaultModules('dt2'), ['digikit/debug', 'digikit/remote']);
  assert.equal(edition.kind, 'developer');
});

test('a host that fails or stays silent leaves the app running as the user edition, with the failure as a value', async () => {
  const failed = await resolveEdition({ edition: () => Promise.reject(new Error('no')) }, () => true);
  assert.equal(failed.edition.kind, 'user');
  assert.equal(failed.failure?.message, 'no');
  assert.match(editionFailureText(failed.failure!), /could not be read.*user edition.*no$/);
  vi.useFakeTimers();
  try {
    const silent = resolveEdition({ edition: () => new Promise(() => {}) }, () => true);
    await vi.advanceTimersByTimeAsync(HOST_EDITION_TIMEOUT_MS);
    const { edition, failure } = await silent;
    assert.equal(edition.kind, 'user');
    assert.match(failure?.message ?? '', /within 10 s/);
  } finally {
    vi.useRealTimers();
  }
});
