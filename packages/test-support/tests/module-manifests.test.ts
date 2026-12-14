import assert from 'node:assert/strict';
import { test } from 'vitest';
import { readManifest } from '../src/emulator/module-manifests.ts';
import { repoRoot } from '../src/index.ts';

test('an unknown id is the unknown-module error', () => {
  assert.throws(() => readManifest('no/such', repoRoot()), /unknown module "no\/such"/);
});

test('a fixture service is found by the module roots', () => {
  assert.equal(readManifest('test/local-count', repoRoot()).role, 'service');
});
