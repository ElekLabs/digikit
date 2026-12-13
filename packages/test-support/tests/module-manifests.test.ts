import assert from 'node:assert/strict';
import { test } from 'vitest';
import { moduleManifests, readManifest, type ShowProject } from '../src/emulator/module-manifests.ts';
import { repoRoot } from '../src/index.ts';

test('an id that Nx does not know is the unknown-module error, and leaves the roots alone', () => {
  const root = repoRoot();
  const before = moduleManifests(root).size;
  const show: ShowProject = () => ({ failed: 'Could not find project no/such' });
  assert.throws(() => readManifest('no/such', root, show), /unknown module "no\/such"/);
  assert.equal(moduleManifests(root).size, before);
});

test('a failure of Nx is an error with its message, not an unknown module', () => {
  const show: ShowProject = () => ({ failed: 'daemon crashed' });
  assert.throws(() => readManifest('no/such', repoRoot(), show), /nx show project no\/such failed: daemon crashed/);
});
