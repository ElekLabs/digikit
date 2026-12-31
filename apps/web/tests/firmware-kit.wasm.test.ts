// patchkit.wasm's `pk_sender_*` handles: the Rust sender paces from JS. The image the wasm prepares is checked against the command line in
// firmware-kit.stock.test.ts.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import { builtWasm, readBytes } from './support/patchkit-env.ts';

const wasmPath = builtWasm('patchkit.wasm');

test('the Rust sender paces from JS: the wait is the rest of 2 ms, an error stops it for good', async () => {
  const kit = await PatchKit.create(readBytes(wasmPath), '{"ports":[],"modules":[]}');
  const s = kit.sender(3);
  assert.deepEqual(s.next(100), { kind: 'send', index: 0 });
  assert.deepEqual(s.next(100), { kind: 'wait', ms: 2 });
  assert.deepEqual(s.next(101), { kind: 'wait', ms: 1 });
  assert.deepEqual(s.next(102), { kind: 'send', index: 1 });
  assert.deepEqual(s.next(110), { kind: 'send', index: 2 });
  assert.deepEqual(s.next(110), { kind: 'done' });
  assert.equal(s.sent(), 3);
  s.free();
  const f = kit.sender(5);
  assert.deepEqual(f.next(0), { kind: 'send', index: 0 });
  f.fail();
  assert.deepEqual(f.next(1000), { kind: 'aborted' });
  // a new sender starts from the header, independent of the one that failed
  const n = kit.sender(5);
  assert.deepEqual(n.next(2000), { kind: 'send', index: 0 });
  assert.deepEqual(kit.sender(0).next(0), { kind: 'done' });
});
