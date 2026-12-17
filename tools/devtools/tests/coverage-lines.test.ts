import { describe, expect, it } from 'vitest';
import { audit } from '../coverage/audit.ts';
import { readLcov, writeLcov, type Coverage } from '../coverage/lcov.ts';
import { hitLines, instrumentedLines, lineAt, placedCount, type LinesFile } from '../coverage/line-table.ts';

const table: LinesFile = {
  files: ['a.rs', 'b.rs'],
  // [start, end, file, line]
  ranges: [
    [0, 4, 0, 10],
    [4, 10, 0, 11],
    [10, 14, 1, 3],
    [20, 24, 0, 10],
  ],
};

describe('line table', () => {
  it('counts a line as hit when any instruction of any of its ranges ran', () => {
    const hit = hitLines(table, [2, 22]);
    expect([...hit.get('a.rs')!]).toEqual([10]);
    expect(hit.has('b.rs')).toBe(false);
  });

  it('puts an offset between two ranges on no line, and the end of a range on the next', () => {
    expect(lineAt(table, 15)).toBeUndefined();
    expect(lineAt(table, 4)).toEqual({ file: 'a.rs', line: 11 });
    expect(lineAt(table, 24)).toBeUndefined();
  });

  it('counts the instructions that got a line, not the ones between ranges or past the last', () => {
    expect(placedCount(table, [2, 15, 22, 30])).toBe(2);
    expect(placedCount({ files: [], ranges: [] }, [1, 2])).toBe(0);
  });

  it('instruments every line that has code once', () => {
    const lines = instrumentedLines(table);
    expect([...lines.get('a.rs')!].toSorted()).toEqual([10, 11]);
    expect([...lines.get('b.rs')!]).toEqual([3]);
  });
});

describe('lcov', () => {
  const coverage: Coverage = new Map([
    [
      'a.rs',
      {
        lines: new Map([
          [10, 2],
          [11, 0],
        ]),
        functions: new Map([['f,g', { line: 10, count: 2 }]]),
      },
    ],
  ]);

  it('writes the totals of lines and functions', () => {
    const text = writeLcov('device', coverage);
    expect(text).toContain(
      'TN:device\nSF:a.rs\nFN:10,f;g\nFNDA:2,f;g\nFNF:1\nFNH:1\nDA:10,2\nDA:11,0\nLF:2\nLH:1\nend_of_record\n',
    );
  });

  it('reads back what it wrote, keeps the larger count of a line two records share, and drops files that are not ours', () => {
    const text =
      writeLcov('x', coverage) +
      writeLcov('y', new Map([['a.rs', { lines: new Map([[11, 5]]), functions: new Map() }]])) +
      'SF:/other/c.rs\nDA:1,1\nend_of_record\n';
    const read = readLcov(text, (p) => (p.startsWith('/') ? undefined : p));
    expect([...read.keys()]).toEqual(['a.rs']);
    expect(read.get('a.rs')!.lines.get(11)).toBe(5);
    expect(read.get('a.rs')!.lines.get(10)).toBe(2);
  });
});

describe('audit', () => {
  const lines = (...n: number[]) => new Map([['a.rs', new Set(n)]]);
  const cases = [
    { device: 'devA', file: 't1', test: 'boots', startUsed: 'cold', lines: lines(1, 2) },
    { device: 'devA', file: 't2', test: 'sends', startUsed: 'cold', lines: lines(1, 2, 3, 4) },
    { device: 'devA', file: 't3', test: 'sends again', startUsed: 'cold', lines: lines(1, 2, 3) },
    { device: 'devA', file: 't4', test: 'routes', startUsed: 'cold', lines: lines(1, 2, 5, 6, 7) },
  ];

  it('leaves out the lines every case ran and counts the lines only one test reaches', () => {
    const result = audit(cases, { minUnique: 0, lower: new Map() });
    expect(result.baseline).toEqual({ devA: 2 });
    const by = Object.fromEntries(result.tests.map((t) => [t.test, t]));
    expect(by['boots']).toMatchObject({ beyondBaseline: 0, unique: 0 });
    expect(by['sends']).toMatchObject({ beyondBaseline: 2, unique: 1 });
    expect(by['sends again']).toMatchObject({ beyondBaseline: 1, unique: 0 });
    expect(by['routes']).toMatchObject({ beyondBaseline: 3, unique: 3 });
    expect(by['sends again']?.flags).toContain('merge-or-drop');
    expect(by['routes']?.flags).toEqual([]);
  });

  it('flags a test whose lines a lower level covers, and counts the overlap per file', () => {
    const result = audit(cases, { minUnique: 0, lower: new Map([['unit', lines(3, 4, 99)]]) });
    const by = Object.fromEntries(result.tests.map((t) => [t.test, t]));
    expect(by['sends']).toMatchObject({ lowerCovered: 2, flags: expect.arrayContaining(['move-down']) });
    expect(by['routes']?.flags).not.toContain('move-down');
    expect(result.overlap).toEqual([{ file: 'a.rs', device: 7, both: { unit: 2 } }]);
  });

  it('adds the lines of the boot and smoke tests to the baseline', () => {
    const result = audit(cases, { minUnique: 0, lower: new Map(), baselineFiles: /^t2$/ });
    expect(result.baseline).toEqual({ devA: 4 });
  });
});
