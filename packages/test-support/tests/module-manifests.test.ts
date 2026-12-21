import assert from 'node:assert/strict';
import { test } from 'vitest';
import { closureOf, readManifest, type ModuleManifest } from '../src/emulator/module-manifests.ts';
import { repoRoot } from '../src/index.ts';

test('an unknown id is the unknown-module error', () => {
  assert.throws(() => readManifest('no/such', repoRoot()), /unknown module "no\/such"/);
});

test('a fixture service is found by the module roots', () => {
  assert.equal(readManifest('core/services/local-count', repoRoot()).role, 'service');
});

test('closureOf lists each required module once', () => {
  const m = (id: string, requires: string[] = []): ModuleManifest => ({ id, dir: `/x/${id}`, requires, objects: [] });
  const library: Record<string, ModuleManifest> = {
    'core/base': m('core/base', ['core/adapter']),
    'core/adapter': m('core/adapter'),
  };
  const read = (id: string) => library[id]!;
  assert.deepEqual(closureOf(['core/base', 'core/adapter'], read), ['core/base', 'core/adapter']);
});
