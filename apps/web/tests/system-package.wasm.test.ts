import assert from 'node:assert/strict';
import { test } from 'vitest';
import { PatchKit } from '@digi/workbench-core/patch/patchkit-core.ts';
import { builtWasm, readBytes } from './support/patchkit-env';

test('browser package planning preserves native installation order and refusals', async () => {
  const kit = await PatchKit.create(readBytes(builtWasm('patchkit.wasm')), '{"ports":[],"modules":[]}');
  const facts = '{"cores":{"dt2":["image:aa"]}}';
  const plan = (repair: boolean, moduleSupport: boolean, verifiedPackageOnCard: boolean, image = 'aa') =>
    kit.systemPackagePlan({
      repair,
      moduleSupport,
      verifiedPackageOnCard,
      device: 'dt2',
      image,
      name: '',
      built: '',
      facts,
    });
  assert.deepEqual(plan(false, false, false), { actions: ['put', 'verify', 'restart', 'confirm_support'] });
  assert.deepEqual(plan(true, false, false), { actions: ['put', 'verify', 'restart', 'confirm_support'] });
  assert.deepEqual(plan(true, false, true), { actions: ['retry', 'restart', 'confirm_support'] });
  assert.deepEqual(plan(false, true, false), {
    actions: ['put', 'verify', 'restart', 'wait_for_boot', 'confirm_support'],
  });
  assert.deepEqual(plan(false, true, true), { actions: [] });
  assert.throws(() => plan(false, false, true), /needs a retry/);
  assert.throws(() => plan(true, true, false), /already has module support/);
  assert.throws(() => plan(true, true, true), /already has module support/);
  assert.deepEqual(plan(false, false, false, 'bb'), {
    flashNeeded: "The firmware on this device cannot run this update. Flash this release's firmware first.",
  });
});
