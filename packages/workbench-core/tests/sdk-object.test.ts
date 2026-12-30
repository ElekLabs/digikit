import assert from 'node:assert/strict';
import { test } from 'vitest';
import { SdkObject } from '../src/library/wasm/sdk-object.ts';

test('the object is made once; a failed make is made again', async () => {
  const sdk = new SdkObject();
  let makes = 0;
  await assert.rejects(
    sdk.get(async () => Promise.reject(new Error('cc1 failed'))),
    /cc1 failed/,
  );
  const make = async () => new Uint8Array([++makes]);
  assert.deepEqual(await sdk.get(make), new Uint8Array([1]));
  assert.deepEqual(await sdk.get(make), new Uint8Array([1]));
  assert.equal(makes, 1);
});
