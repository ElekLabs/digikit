import { assert, expect, test } from 'vitest';
import { aggregate, markdown } from '../coverage/function-coverage.ts';
import type { CoverageCase } from '../coverage/profiles.ts';

const run = (file: string, name: string, hit: Record<string, string[]>): CoverageCase => ({
  device: 'devA',
  file,
  test: name,
  hit: new Map(Object.entries(hit)),
  insns: new Map(),
  cold: true,
  startUsed: 'cold',
  lostGenerations: 0,
  unresolved: 0,
});

test('totals, never-hit lists and overlaps merge across tests', () => {
  const totals = new Map([
    [
      'devA',
      new Map([
        ['fx', ['a', 'b', 'c']],
        ['lfo', ['x', 'y']],
      ]),
    ],
  ]);
  const report = aggregate(
    [
      run('f1', 't1', { fx: ['a', 'b'] }),
      run('f1', 't2', { fx: ['a'] }),
      run('f2', 't3', { fx: ['a', 'a'], extra: ['z'] }),
    ],
    totals,
    2,
  );
  const d = report.devices.devA;
  assert(d);
  expect(d.modules.find((m) => m.module === 'fx')).toEqual({ module: 'fx', functions: 3, hit: 2, neverHit: ['c'] });
  expect(d.modules.find((m) => m.module === 'lfo')).toEqual({
    module: 'lfo',
    functions: 2,
    hit: 0,
    neverHit: ['x', 'y'],
  });
  // a module the totals lack still reports what ran
  expect(d.modules.find((m) => m.module === 'extra')).toEqual({ module: 'extra', functions: 1, hit: 1, neverHit: [] });
  // a function counts once per test, whatever the repeats inside it
  expect(d.overlaps).toEqual([{ module: 'fx', function: 'a', tests: 3 }]);
  expect(d.tests.map((t) => t.hit)).toEqual([2, 1, 2]);
  expect(d.notCold).toBe(0);
});

test('a window that did not boot cold is counted and flagged', () => {
  const report = aggregate(
    [{ ...run('f1', 't1', { fx: ['a'] }), cold: false }, run('f1', 't2', { fx: ['a'] })],
    new Map(),
  );
  expect(report.devices.devA?.notCold).toBe(1);
  expect(markdown(report)).toContain('1 of 2 windows restored a snapshot instead of booting');
});
