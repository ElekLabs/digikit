// The rule that picked each device run (selection-record.mjs, the `why` of the selection code) and the minutes by rule (gate-history/selection.mjs),
// over fixture data: no real out/ dirs.
import { describe, expect, it } from 'vitest';
import { recordDir, ruleOf } from '../selection-record.mjs';
import { mergeTests } from '../test-subset.mjs';
import { headline, minutesByRule, stampMs } from '../gate-history/selection.mjs';

describe('the rule of a selected test', () => {
  it('keeps the reasons of a test chosen twice', () => {
    const t = (rule) => ({ project: 'p', file: 'f', targets: [], why: [{ rule, file: 'x' }] });
    const got = mergeTests([t('area'), t('owner'), t('named')]);
    expect(got).toHaveLength(1);
    expect(got[0].why.map((w) => w.rule)).toEqual(['area', 'owner', 'named']);
  });

  it('puts the strongest rule first', () => {
    expect(ruleOf([{ rule: 'basic-check' }, { rule: 'owner' }, { rule: 'affected' }])).toBe('owner');
  });
});

describe('minutes by rule', () => {
  const row = (key, total, wait = 0) => ({ key, id: key, total, wait, run: total - wait });
  const owned = { scope: 'owned', deviceRuns: [{ id: 'p:test-device--a--dn2', rule: 'area' }] };

  it('sums task, wait and run minutes per rule, with older runs unrecorded', () => {
    const out = minutesByRule([
      {
        record: owned,
        rows: [row('p:test-device--a--dn2', 600, 120), row('p:test-device--z--dn2', 60), row('p:lint', 999)],
      },
      { record: null, rows: [row('q:test-device--b--dt2', 300, 100)] },
      { record: { scope: 'all', deviceRuns: [] }, rows: [row('q:test-device--c--st', 60)] },
    ]);
    expect(out.map((r) => [r.rule, r.deviceRuns, r.taskMin, r.waitMin, r.runMin])).toEqual([
      ['area', 1, 10, 2, 8],
      ['unrecorded', 1, 5, 100 / 60, 200 / 60],
      ['unlisted', 1, 1, 0, 1],
      ['all', 1, 1, 0, 1],
    ]);
  });
});

describe('headline numbers', () => {
  const run = (target, ms, code = 0, id = `p:${target}`) => ({ target, ms, code, id });

  it('counts device runs only for the hit rate and failers, all tasks for the share', () => {
    const executed = [
      run('test-device--a--dn2', 60000),
      run('test-device--a--dn2', 60000, 1),
      run('test-device--a--dn2', 60000, 1),
      run('test-device--dn2', 60000),
      run('test-device', 5000),
      run('lint', 60000),
    ];
    const got = headline(executed, [run('test-device--a--dn2', 1), run('lint', 1)]);
    expect(got).toMatchObject({ hits: 1, executedDeviceRuns: 4, hitRate: 0.2 });
    expect(got.deviceMin).toBeCloseTo(4);
    expect(got.share).toBeCloseTo(4 / (4 + 1 + 5 / 60));
    expect(got.failers).toEqual([{ id: 'p:test-device--a--dn2', n: 2 }]);
  });

  it('reads the stamp of a gate run dir', () => {
    expect(stampMs('2026-12-04T17-09-12-683Z-device')).toBe(Date.parse('2026-12-04T17:09:12.683Z'));
    expect(stampMs('2026-12-04T17-09-12-683Z-subset')).toBe(Date.parse('2026-12-04T17:09:12.683Z'));
  });
});

describe('where a run writes its selection record', () => {
  const now = new Date('2026-12-13T10:00:00.000Z');
  it('uses the gate trace dir when there is one, and a dir of its own for a direct gate run', () => {
    expect(recordDir({ env: { DIGI_TRACE_DIR: '/t/x' }, gate: true, root: '/r', now })).toBe('/t/x');
    expect(recordDir({ env: {}, gate: true, root: '/r', now })).toBe(
      '/r/out/runs/gate/2026-12-13T10-00-00-000Z-subset',
    );
  });
  it('writes nothing for a run that is no gate run and has no trace dir', () => {
    expect(recordDir({ env: {}, gate: false, root: '/r', now })).toBeUndefined();
  });
});
