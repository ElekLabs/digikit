import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { RuntimePlan } from '../src/rig/runtime-plan.ts';
import { machineTableHoles } from '../src/safety/write-safety.ts';

const planOf = (symbols: Record<string, number>): RuntimePlan =>
  ({ base: { device: 'st', version: '1.42', syx_sha256: '' }, modules: [], symbols, output: null }) as RuntimePlan;

const A = 0x478d0000;
const TABLE = 3200;

test('each machine table is exempt for its declared size, the last one included, whatever follows it', () => {
  const plan = planOf({
    'core/rows@1:mf_ram_a': A,
    'core/rows@1:mf_ram_b': A + TABLE,
    'core/rows@1:mf_ram_c': A + 2 * TABLE,
    'core/rows@1:neighbour': A + 2 * TABLE + 8, // a static right behind the last table keeps its watch
  });
  assert.deepEqual(machineTableHoles(plan, TABLE), [
    [A, TABLE],
    [A + TABLE, TABLE],
    [A + 2 * TABLE, TABLE],
  ]);
});

test('a plan without the tables has no hole, and a plan with only some of them is refused', () => {
  assert.deepEqual(machineTableHoles(planOf({ 'core/runtime@1:DKRT_STAGE': 1 }), TABLE), []);
  assert.throws(
    () => machineTableHoles(planOf({ 'core/rows@1:mf_ram_a': A, 'core/rows@1:mf_ram_b': A + TABLE }), TABLE),
    /only/,
  );
});

test('tables closer than the declared size are refused', () => {
  const plan = planOf({
    'core/rows@1:mf_ram_a': A,
    'core/rows@1:mf_ram_b': A + TABLE - 4,
    'core/rows@1:mf_ram_c': A + 2 * TABLE,
  });
  assert.throws(() => machineTableHoles(plan, TABLE), /under a table/);
});
