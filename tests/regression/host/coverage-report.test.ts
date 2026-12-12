import { expect, test } from 'vitest';
import { generationGroups } from '../runtime/coverage-generations.ts';
import { aggregate, markdown, type CoverageCase } from '../runtime/coverage-report.ts';

const run = (file: string, name: string, hit: Record<string, string[]>): CoverageCase => ({
  device: 'devA',
  file,
  test: name,
  hit: new Map(Object.entries(hit)),
  insns: new Map(),
  cold: true,
  lostGenerations: 0,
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
  expect(d.notCold).toBe(0);
});

test('a window that did not boot cold is counted and flagged', () => {
  const report = aggregate(
    [{ ...run('f1', 't1', { fx: ['a'] }), cold: false }, run('f1', 't2', { fx: ['a'] })],
    new Map(),
  );
  expect(report.devices.devA!.notCold).toBe(1);
  expect(markdown(report)).toContain('1 of 2 windows did not start from a cold boot');
});

test('a replaced runtime resolves with its own load table, and one without a table is lost', () => {
  const at = (base: number) => [{ id: 'fx/a', base, size: 0x1000, fini: 0 }];
  const dump = {
    generation: 3,
    hits: [0x9000],
    retired: [
      { generation: 1, hits: [0x2000, 0x2004] },
      { generation: 2, hits: [0x5000] },
    ],
  };
  const { groups, lost } = generationGroups(dump, new Map([[1, at(0x2000)]]), at(0x9000));
  expect(groups.map((g) => [g.loads[0]!.base, g.hits])).toEqual([
    [0x9000, [0x9000]],
    [0x2000, [0x2000, 0x2004]],
  ]);
  expect(lost).toEqual({ generations: 1, insns: 1 });
});
