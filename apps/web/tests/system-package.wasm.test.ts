import assert from 'node:assert/strict';
import { test } from 'vitest';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import { readBytes, wasmPath } from './support/patchkit-env';

test('browser package planning preserves native installation order and refusals', async () => {
  const kit = await PatchKit.create(readBytes(wasmPath), '{"ports":[],"modules":[]}');
  const facts = '{"cores":{"dt2":["0.1.0"]}}';
  const plan = (repair: boolean, moduleSupport: boolean, verifiedPackageOnCard: boolean, core = 0x100) =>
    kit.systemPackagePlan({
      repair,
      moduleSupport,
      verifiedPackageOnCard,
      device: 'dt2',
      core,
      name: '',
      built: '',
      facts,
    });
  assert.deepEqual(plan(false, false, false), ['put', 'verify', 'restart', 'confirm_support']);
  assert.deepEqual(plan(true, false, false), ['put', 'verify', 'restart', 'confirm_support']);
  assert.deepEqual(plan(true, false, true), ['retry', 'restart', 'confirm_support']);
  assert.deepEqual(plan(false, true, false), ['put', 'verify', 'restart', 'wait_for_boot', 'confirm_support']);
  assert.deepEqual(plan(false, true, true), []);
  assert.throws(() => plan(false, false, true), /needs a retry/);
  assert.throws(() => plan(true, true, false), /already has module support/);
  assert.throws(() => plan(true, true, true), /already has module support/);
  assert.throws(() => plan(false, false, false, 0x200), /Flash needed/);
});
