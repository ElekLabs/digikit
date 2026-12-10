// The job share of a heavy run and the background-QoS decision (tools/nx/resources.mjs jobShare, tools/nx/qos.mjs qosPrefix).
import { describe, expect, it } from 'vitest';
import { jobShare } from '../resources.mjs';
import { qosPrefix } from '../qos.mjs';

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

describe('qosPrefix', () => {
  const base = {
    platform: 'darwin',
    env: {},
    hasTaskpolicy: true,
    holderBranch: 'feat/other',
    branches: ['tools/x', 'x'],
  };
  it('demotes a lane that does not hold the merge slot', () => {
    expect(qosPrefix(base)).toEqual(['taskpolicy', '-c', 'utility', 'env', 'DIGI_QOS=background']);
    expect(qosPrefix({ ...base, holderBranch: undefined })).toHaveLength(5);
  });
  it('leaves the merge-slot holder at full speed, by branch or upstream name', () => {
    expect(qosPrefix({ ...base, holderBranch: 'x' })).toEqual([]);
  });
  it('wraps nothing below a demoted run or when the person opts out', () => {
    expect(qosPrefix({ ...base, env: { DIGI_QOS: 'background' } })).toEqual([]);
    expect(qosPrefix({ ...base, env: { DIGI_QOS: 'full' } })).toEqual([]);
  });
  it('is a no-op off macOS or without taskpolicy', () => {
    expect(qosPrefix({ ...base, platform: 'linux' })).toEqual([]);
    expect(qosPrefix({ ...base, hasTaskpolicy: false })).toEqual([]);
  });
});
