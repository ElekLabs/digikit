import assert from 'node:assert/strict';
import { test } from 'vitest';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import type { DkBootReport } from '@digi/dk-session';
import { safeBootAction } from '../src/dev/safe-boot.ts';

const boot = (reason: number, coreCause = 0): DkBootReport => ({
  sequence: 1,
  counter: 1,
  reason,
  coreCause,
  stable: false,
  selected: 0,
  loaded: 0,
  results: [],
});

test('a normal boot continues', () => {
  assert.equal(safeBootAction('target', { safe_mode: false, boot: boot(BOOT_LEVEL.SAFE_NONE) }).action, 'continue');
});

test('core-only from a missing or refused package fails and stops the daemon', () => {
  for (const cause of [
    BOOT_LEVEL.CORE_MISSING,
    BOOT_LEVEL.CORE_INCOMPATIBLE,
    BOOT_LEVEL.CORE_DAMAGED,
    BOOT_LEVEL.CORE_UNREADABLE,
  ]) {
    const verdict = safeBootAction('target', { safe_mode: true, boot: boot(BOOT_LEVEL.SAFE_CORE_ONLY, cause) });
    assert.equal(verdict.action, 'fail-stop');
  }
});

test('every other safe level fails and keeps the daemon', () => {
  for (const reason of [BOOT_LEVEL.SAFE_FLAG, BOOT_LEVEL.SAFE_KEY, BOOT_LEVEL.SAFE_DSP, BOOT_LEVEL.SAFE_PANIC]) {
    assert.equal(safeBootAction('target', { safe_mode: true, boot: boot(reason) }).action, 'fail-keep');
  }
  const crashes = boot(BOOT_LEVEL.SAFE_CORE_ONLY, BOOT_LEVEL.CORE_CRASHES);
  assert.equal(safeBootAction('target', { safe_mode: true, boot: crashes }).action, 'fail-keep');
});

test('safe mode without a boot report keeps the daemon', () => {
  assert.equal(safeBootAction('target', { safe_mode: true }).action, 'fail-keep');
});
