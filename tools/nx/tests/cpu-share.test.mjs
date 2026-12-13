// The job share of a heavy run (tools/nx/resources.mjs jobShare).
import { describe, expect, it } from 'vitest';
import { compileJobs, jobShare } from '../resources.mjs';

describe('jobShare', () => {
  it('gives an idle machine the whole budget and divides it among holders', () => {
    expect(jobShare(12, 0)).toBe(12);
    expect(jobShare(12, 1)).toBe(6);
    expect(jobShare(12, 3)).toBe(3);
  });
  it('keeps a floor of two and never exceeds the budget', () => {
    expect(jobShare(12, 9)).toBe(2);
    expect(jobShare(4, 3)).toBe(2);
    expect(jobShare(2, 5)).toBe(2);
    expect(jobShare(1, 0)).toBe(1);
  });
  it('counts a run inside a holder as one of the holders', () => {
    expect(jobShare(12, 1, true)).toBe(12);
    expect(jobShare(12, 3, true)).toBe(4);
  });
});

describe('compileJobs', () => {
  it('takes a slot share of the cores, and DIGI_JOBS when set', () => {
    expect(compileJobs(16, {})).toBe(4);
    expect(compileJobs(2, {})).toBe(1);
    expect(compileJobs(16, { DIGI_JOBS: '9' })).toBe(9);
    expect(compileJobs(16, { DIGI_JOBS: '0' })).toBe(4);
    expect(compileJobs(16, { DIGI_JOBS: 'x', DIGI_BENCH_SLOTS: '2' })).toBe(8);
  });
});
