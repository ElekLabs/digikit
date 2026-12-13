import { describe, expect, it } from 'vitest';
import { DEFAULT_WALL_SHARE, estimateLines, expectedWall, medians, wallClock, wallShare } from '../estimate.mjs';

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
  const MIN = 60000;
  // A gate-sized run: 30 tasks of 2 minutes (60 minutes of task time) that take `wallMin` minutes from first start to last end.
  const gate = (at, wallMin) =>
    Array.from({ length: 30 }, (_, i) => ({
      status: 'success',
      start: at + Math.round(((wallMin - 2) * MIN * i) / 29),
      ms: 2 * MIN,
    }));
  it('calibrates the wall share from the median of past gate runs', () => {
    const day = 24 * 60 * MIN;
    const runs = [...gate(0, 30), ...gate(day, 12), ...gate(2 * day, 24)];
    expect(wallShare(runs)).toBeCloseTo(0.4, 5);
  });
  it('keeps the default share without enough gate-sized runs', () => {
    expect(wallShare([...gate(0, 30), { status: 'success', start: 1e9, ms: MIN }])).toBe(DEFAULT_WALL_SHARE);
  });
  it('expects at least the perfect schedule and the calibrated share of the task time', () => {
    expect(expectedWall([10 * MIN, 10 * MIN], 2, 0.1)).toBe(10 * MIN);
    expect(expectedWall(Array(10).fill(10 * MIN), 12, 0.35)).toBe(35 * MIN);
  });
});
