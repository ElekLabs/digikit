// Wait reasons of the status page (tools/nx/status/web/reasons.js): classes, plain words, the summary and the series.
import { describe, expect, it } from 'vitest';
import {
  blockingSummary,
  classifyReason,
  describeReason,
  reasonCounts,
  waitReasonFor,
  waitSeries,
} from '../status/web/reasons.js';

const BUDGET = 'cores 11 in use + 3 > budget 12';
const LOCK = 'another waiter is deciding (admit lock held)';
const IDLE = 'idle 1.8 < 5 (reserve 4 + 1)';
const emu = { budgeted: 11, actual: 5.7, budget: 12 };
const waiter = (reason, lane = 'a', target = 't') => ({ lane, target, reason });

describe('wait reasons', () => {
  it('classifies the admission decisions', () => {
    expect(classifyReason(BUDGET)).toMatchObject({ cls: 'budget', inUse: 11, needed: 3, budget: 12 });
    expect(classifyReason(IDLE)).toMatchObject({ cls: 'machine', idle: 1.8, needed: 5 });
    expect(classifyReason(LOCK).cls).toBe('queue');
    expect(classifyReason('behind a higher-priority waiter').cls).toBe('queue');
    expect(classifyReason('all 4 slots in use').cls).toBe('other');
    expect(classifyReason(undefined).cls).toBe('other');
  });

  it('says it in plain words with the measured figures', () => {
    expect(describeReason(BUDGET, emu)).toBe('budget full (11 budgeted, 5.7 actual)');
    expect(describeReason(IDLE, emu)).toBe('machine busy (idle 1.8, needs 5)');
    expect(describeReason(LOCK, emu)).toBe('next in line (another waiter is deciding)');
    expect(describeReason(undefined, emu)).toBe('no decision recorded yet');
  });

  it('counts per class and summarises by the blocking cause, queue as secondary', () => {
    const waiting = [waiter(BUDGET), waiter(BUDGET), waiter(LOCK), waiter(IDLE)];
    expect(reasonCounts(waiting)).toEqual({ budget: 2, machine: 1, queue: 1, other: 0 });
    expect(blockingSummary(waiting, emu)).toBe(
      '2 on the core budget, 1 on machine load, 1 next in line behind the admit lock',
    );
    expect(blockingSummary([waiter(LOCK)], emu)).toBe(
      'queued behind the core budget, 1 next in line behind the admit lock',
    );
    expect(blockingSummary([], emu)).toBeUndefined();
  });

  it('finds the reason a task waited, preferring a blocking decision over the queue', () => {
    const samples = [
      { at: 1000, emu, waiting: [waiter(BUDGET)] },
      { at: 3000, emu, waiting: [waiter(LOCK)] },
      { at: 90_000, emu, waiting: [waiter(IDLE)] },
    ];
    expect(waitReasonFor(samples, 'a', 't', 0, 5000)?.reason).toBe(BUDGET);
    expect(waitReasonFor([samples[1]], 'a', 't', 0, 5000)?.reason).toBe(LOCK);
    expect(waitReasonFor(samples, 'b', 't', 0, 5000)).toBeUndefined();
  });

  it('gives the waiters per class over time', () => {
    expect(waitSeries([{ at: 5, waiting: [waiter(BUDGET), waiter(LOCK)] }])).toEqual([
      { at: 5, budget: 1, machine: 0, queue: 1, other: 0 },
    ]);
  });
});
