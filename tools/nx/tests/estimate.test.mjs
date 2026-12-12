import { describe, expect, it } from 'vitest';
import { estimateLines, medians, wallClock } from '../estimate.mjs';

describe('estimate', () => {
  it('takes the median of successful runs only', () => {
    const runs = [10, 30, 20].map((ms) => ({ id: 'a:t', status: 'success', ms }));
    expect(medians([...runs, { id: 'a:t', status: 'failure', ms: 999 }])).toEqual({ 'a:t': 20 });
  });
  it('schedules longest first on the slots', () => {
    expect(wallClock([60, 30, 30, 20], 2)).toBe(80);
    expect(wallClock([], 4)).toBe(0);
  });
  it('lists tasks without history as unknown', () => {
    const lines = estimateLines(['a:t', 'b:t'], { 'a:t': 120000 }, 2);
    expect(lines[0]).toContain('1 of 2 tasks with history');
    expect(lines[1]).toContain('b:t');
  });
});
