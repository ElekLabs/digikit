import assert from 'node:assert/strict';
import { test } from 'vitest';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import { readBytes, wasmPath } from './support/patchkit-env';

test('browser package planning preserves native installation order and refusals', async () => {
  const kit = await PatchKit.create(readBytes(wasmPath), '{"ports":[],"modules":[]}');
  const plan = (repair: boolean, moduleSupport: boolean, verifiedPackageOnCard: boolean, core = 0x10000) =>
    kit.systemPackagePlan({ repair, moduleSupport, verifiedPackageOnCard, device: 'dt2', core, runtime: 0x10000 });
  assert.deepEqual(plan(false, false, false), ['put', 'verify', 'restart', 'confirm_support']);
  assert.deepEqual(plan(true, false, false), ['put', 'verify', 'restart', 'confirm_support']);
  assert.deepEqual(plan(true, false, true), ['retry', 'restart', 'confirm_support']);
  assert.deepEqual(plan(false, true, false), ['put', 'verify', 'restart', 'wait_for_boot', 'confirm_support']);
  assert.deepEqual(plan(false, true, true), []);
  assert.throws(() => plan(false, false, true), /needs a retry/);
  assert.throws(() => plan(true, true, false), /already has module support/);
  assert.throws(() => plan(true, true, true), /already has module support/);
  assert.throws(() => plan(false, false, false, 1), /Flash needed/);
});
