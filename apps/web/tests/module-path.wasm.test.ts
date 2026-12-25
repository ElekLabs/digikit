// The store path of a packed module (`moduleStorePathOf`, packages/test-support): the folder comes from the group patchkit.wasm decodes from the header's records. The expected
// folders are what the reader this replaced (a private KEYS-group reader) gave for the same files. Skips when patchkit.wasm is not built.
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { test } from 'vitest';
import { moduleStorePathOf } from '@digi/test-support';
import { dkm } from './support/dkm.ts';
import { wasmPath } from './support/patchkit-env.ts';

const CASES: [string, Uint8Array, string][] = [
  ['machine', dkm('a', { machine: 2 }), 'machine'],
  ['effect', dkm('b', { fx: 1 }), 'fx'],
  ['lfo shape', dkm('c', { lfo: 3 }), 'lfo-shape'],
  ['machine before effect', dkm('d', { machine: 1, fx: 1 }), 'machine'],
  ['effect before lfo shape', dkm('e', { fx: 1, lfo: 1 }), 'fx'],
  ['no keys', dkm('f'), 'tool'],
  ['service role', dkm('g', { role: 1, machine: 1 }), 'tool'],
  ['short stand-in', new Uint8Array(10), 'tool'],
];

/** No readable table, so no type and no store path. */
const UNKNOWN: [string, Uint8Array][] = [
  ['older table', dkm('h', { machine: 1, tableVersion: 3 })],
  ['newer table', dkm('i', { machine: 1, tableVersion: 5 })],
];

test.skipIf(!existsSync(wasmPath))('the store path folder follows the group of the decoded header', () => {
  for (const [name, bytes, folder] of CASES) {
    const path = moduleStorePathOf('digikit/x', bytes);
    assert.equal(path, `modules/${folder}/digikit-x.dkm`, name);
    assert.equal(moduleStorePathOf('digikit/x', bytes, 'custom'), path.replace(/[^/]*$/, 'custom.dkm'), name);
  }
  for (const [name, bytes] of UNKNOWN)
    assert.throws(() => moduleStorePathOf('digikit/x', bytes), /no store path/, name);
});
