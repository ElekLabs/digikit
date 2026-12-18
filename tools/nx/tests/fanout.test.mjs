// The fan-out decision (tools/nx/tia/fanout.mjs) over fakes: what a file reaches by Nx and by the map, and how that classifies.
import { describe, expect, it } from 'vitest';
import { attributable, classify, executedFanOut, mappedAreas, nxFanOut, parseChurn, rows } from '../tia/fanout.mjs';

const input = (file) => ({ kind: 'input-file', file, pattern: file });
const dep = (producer) => ({ kind: 'dependent-output', producer });
const entry = (stem, device, files) => ({
  test: `${stem} a case`,
  device,
  commit: 'c',
  files: Object.fromEntries(Object.entries(files).map(([f, lines]) => [f, { sha256: 'h', lines }])),
});

describe('nxFanOut', () => {
  const projects = [
    { name: 'lib', root: 'lib', config: { build: { outputs: ['{projectRoot}/dist'] } } },
    { name: 'objs', root: 'objs', config: { build: { outputs: ['{projectRoot}/build/x.dko.json'] } } },
    { name: 'p', root: 'p', config: {} },
  ];
  const reasons = new Map([
    ['lib:build', [input('lib/a.rs')]],
    ['objs:build', [input('objs/m.c')]],
    ['p:test-device--one--dn2', [dep('lib:build'), input('p/one.device.test.ts')]],
    ['p:test-device--two--dn2', [dep('objs:build')]],
    ['p:test-device--one--dt2', [dep('lib:build')]],
  ]);
  it('walks through a producer to the device runs that wait for it, and ends at a committed object', () => {
    const r = nxFanOut(reasons, projects, ['lib/a.rs', 'objs/m.c', 'p/one.device.test.ts', 'nowhere.txt']);
    expect(r.get('lib/a.rs').toSorted()).toEqual(['p:test-device--one--dn2', 'p:test-device--one--dt2']);
    expect(r.get('objs/m.c')).toEqual([]);
    expect(r.get('p/one.device.test.ts')).toEqual(['p:test-device--one--dn2']);
    expect(r.get('nowhere.txt')).toEqual([]);
  });
});

describe('executedFanOut', () => {
  it('counts device runs (device and test file) whose entries ran a line, not entries or empty line lists', () => {
    const e = [
      entry('a', 'dn2', { 'x.rs': [1] }),
      entry('a', 'dn2', { 'x.rs': [2] }),
      entry('a', 'dt2', { 'x.rs': [] }),
      entry('b', 'dn2', { 'x.rs': [3] }),
    ];
    const { byFile, runs } = executedFanOut(e);
    expect([...byFile.get('x.rs')].toSorted()).toEqual(['dn2/a', 'dn2/b']);
    expect(runs.size).toBe(3);
  });
});

describe('attributable', () => {
  const areas = mappedAreas(['services/machines/src/a.rs']);
  it('is guest code in an area the map holds; anything else is outside the map', () => {
    expect(attributable('services/machines/src/b.rs', areas)).toBe(true);
    expect(attributable('services/machines/README.md', areas)).toBe(false);
    expect(attributable('packages/emulator/src/a.rs', areas)).toBe(false);
  });
});

describe('classify', () => {
  it('names the four cases and leaves what the map cannot judge', () => {
    expect(classify({ nx: 1, exec: 0, churn90: 50 })).toBe('over-coupled');
    expect(classify({ nx: 1, exec: 0.5, churn90: 20 })).toBe('central-hot');
    expect(classify({ nx: 1, exec: 0.5, churn90: 1 })).toBe('central-cold');
    expect(classify({ nx: 1, exec: undefined, churn90: 20 })).toBe('unattributed');
    expect(classify({ nx: 0.1, exec: 0.1, churn90: 20 })).toBe('fine');
  });
});

describe('rows', () => {
  it('ranks by Nx fan-out times 90-day churn, drops files with no churn, and treats a file newer than the map as outside it', () => {
    const list = rows({
      files: ['services/m/a.rs', 'services/m/new.rs', 'services/m/idle.rs'],
      nx: new Map([
        ['services/m/a.rs', ['t1', 't2']],
        ['services/m/new.rs', ['t1', 't2', 't3']],
        ['services/m/idle.rs', ['t1']],
      ]),
      exec: new Map([['services/m/a.rs', new Set(['dn2/x'])]]),
      execRuns: 40,
      nxRuns: 40,
      areas: new Set(['services/m']),
      churn30: new Map(),
      churn90: new Map([
        ['services/m/a.rs', 10],
        ['services/m/new.rs', 1],
      ]),
      existedAtMap: new Set(['services/m/a.rs', 'services/m/idle.rs']),
    });
    expect(list.map((r) => [r.file, r.weight, r.exec, r.class])).toEqual([
      ['services/m/a.rs', 20, 1, 'fine'],
      ['services/m/new.rs', 3, undefined, 'fine'],
    ]);
    expect(list[1].exec).toBeUndefined();
  });
});

describe('parseChurn', () => {
  it('counts the commits a file appears in', () => {
    expect(parseChurn('a\nb\n\na\n').get('a')).toBe(2);
  });
});
