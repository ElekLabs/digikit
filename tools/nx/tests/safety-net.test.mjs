// The safety-net record and its staleness rule over fake records and a fake clock.
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  addRun,
  describeRun,
  failedHalves,
  failureWarning,
  halvesRun,
  KEEP_RUNS,
  lastFullRun,
  makeRun,
  misclassified,
  parseRecord,
  staleness,
} from '../safety-net/record.mjs';
import { readRecord, writeRun } from '../safety-net/store.mjs';
import { plan } from '../safety-net.mjs';

const H = 3600000;
const run = (over = {}) =>
  makeRun({
    at: 100 * H,
    commit: 'abcdef0123456789',
    base: 'b',
    tier: 'merge',
    halves: 4,
    failed: [],
    minutes: 3,
    ...over,
  });

describe('the run record', () => {
  it('is pass, fail or none by halves and failures', () => {
    expect(run().result).toBe('pass');
    expect(run({ halves: 0 }).result).toBe('none');
    expect(run({ failed: [{ id: 'p:t', guestKey: 'fail' }] }).result).toBe('fail');
  });

  it('names the halves that pass with the guest key as the misclassification signal', () => {
    const r = run({
      failed: [
        { id: 'a:x', guestKey: 'pass' },
        { id: 'b:y', guestKey: 'fail' },
      ],
    });
    expect(misclassified(r)).toEqual(['a:x']);
    expect(describeRun(r, 101 * H)).toContain('1 pass with the guest key');
    expect(failureWarning({ runs: [r] })).toContain('a:x pass with the guest key');
  });

  it('keeps the newest runs and survives an unreadable file', () => {
    let record = parseRecord('not json');
    expect(record.runs).toEqual([]);
    for (let i = 0; i < KEEP_RUNS + 3; i++) record = addRun(record, run({ at: i }));
    expect(record.runs).toHaveLength(KEEP_RUNS);
    expect(record.runs.at(-1).at).toBe(KEEP_RUNS + 2);
  });

  it('is written to and read back from the common dir', () => {
    const dir = mkdtempSync(join(tmpdir(), 'safety-net-'));
    try {
      writeRun(run(), dir);
      writeRun(run({ at: 101 * H }), dir);
      expect(readRecord(dir).runs.map((r) => r.at)).toEqual([100 * H, 101 * H]);
    } finally {
      rmSync(dir, { recursive: true });
    }
  });
});

describe('reading a run from its output', () => {
  it('finds failed halves in the compactor and the raw Nx lines, once each', () => {
    const lines = [
      '✔ nx run a:test-device--x--dn2',
      '✖ b:test-device--y--dt2  at 12 s',
      '[device] ✖ nx run b:test-device--y--dt2',
      'noise',
    ];
    expect(failedHalves(lines)).toEqual(['b:test-device--y--dt2']);
  });

  it('counts the halves from the rig preflight line or the finished tasks', () => {
    expect(halvesRun(['test:subset: rig preflight: 7 halves, 0 problems'])).toBe(7);
    expect(halvesRun(['✔ nx run a:b', '✖ c:d  at 1 s'])).toBe(2);
  });
});

describe('staleness', () => {
  const record = { runs: [run()] };
  const at = (hours, mergesBehind) => staleness({ record, now: (100 + hours) * H, mergesBehind });

  it('is quiet inside 24 hours and 5 merges', () => {
    expect(at(23, 5)).toBeUndefined();
  });

  it('warns after 24 hours, after more than 5 merges, and for an unknown commit', () => {
    expect(at(25, 0)).toContain('25 h old');
    expect(at(1, 6)).toContain('6 merges behind');
    expect(at(1, undefined)).toContain('not in this clone');
  });

  it('warns when it never ran, and ignores bounded runs', () => {
    expect(staleness({ record: { runs: [] }, now: 0 })).toContain('never run');
    const bounded = { runs: [run({ limit: 2, at: 120 * H })] };
    expect(lastFullRun(bounded)).toBeUndefined();
    expect(staleness({ record: bounded, now: 121 * H, mergesBehind: 0 })).toContain('never run');
  });
});

describe('the plan', () => {
  it('runs the subset selection with the smoke set, or a bounded slice of it', () => {
    expect(plan({ full: false, base: 'B' })[0].args).toEqual([
      'tools/nx/test-subset.mjs',
      '--gate',
      '--base',
      'B',
      '--wide',
      '--run',
    ]);
    expect(plan({ full: true, limit: 2, base: 'B', explain: true })[0].args).toContain('--limit');
  });

  it('covers the whole device tier and the full-tier-only halves with --full', () => {
    expect(plan({ full: true, base: 'B' })).toHaveLength(2);
  });
});
