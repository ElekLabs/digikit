import { expect, test } from 'vitest';
import { aggregate, type CoverageCase } from '../runtime/coverage-report.ts';

const run = (file: string, name: string, hit: Record<string, string[]>): CoverageCase => ({
  device: 'devA',
  file,
  test: name,
  hit: new Map(Object.entries(hit)),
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
  const d = report.devices.devA!;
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
});
