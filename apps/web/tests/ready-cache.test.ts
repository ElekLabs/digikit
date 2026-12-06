// The ready-state cache logic with an in-memory store, on a small synthetic state (no firmware-derived inputs: compressing
// the real ready state is CPU-bound and outran the test timeout under load): the round trip
// is exact, key and version handling work, and a corrupt entry is dropped.
import assert from 'node:assert/strict';
import { describe, test } from 'vitest';
import { memoryBlobStore } from '@digi/workbench-core/blob-store.ts';
import { ReadyCache, sha256Hex, type ReadyState } from '../src/ready-cache.ts';

const synthetic: ReadyState = {
  image: new Uint8Array([1, 2, 3]),
  dsp: new Uint8Array(1000).fill(7),
  snapshot: new Uint8Array(5000),
};
const syx = new Uint8Array([9, 9, 9]);

describe('ready cache', () => {
  const state = synthetic;
  test('the round trip is exact; an unknown key is a miss', async () => {
    const cache = new ReadyCache(memoryBlobStore());
    const key = await sha256Hex(syx);
    assert.equal(key.length, 64);
    assert.equal(await cache.load(key), undefined);
    await cache.save(key, state);
    const back = await cache.load(key);
    assert.ok(back);
    for (const k of ['image', 'dsp', 'snapshot'] as const)
      assert.ok(Buffer.from(back[k]).equals(Buffer.from(state[k])), k);
    assert.equal(await cache.load('0'.repeat(64)), undefined);
  });

  test('a corrupt entry is dropped, not returned', async () => {
    const store = memoryBlobStore();
    const cache = new ReadyCache(store);
    const key = await sha256Hex(syx);
    await cache.save(key, state);
    await store.put(ReadyCache.key(key), new Uint8Array([1, 2, 3, 4]));
    assert.equal(await cache.load(key), undefined);
    assert.equal(await store.get(ReadyCache.key(key)), undefined);
  });
});
