import { describe, expect, test } from 'vitest';
import type { TraceHit } from '../runtime/pc-trace.ts';
import { uiPasses } from '../runtime/ui-passes.ts';

const UI = 1;
const hits = (...events: [label: string, icount: number, task?: number][]): TraceHit[] =>
  events.map(([label, icount, task = UI]) => ({
    label,
    icount,
    task,
    ipl: 0,
    words: [],
    stack: [],
  }));

describe('the UI passes of a recording', () => {
  test('takes the interrupts that run in a pass out of it, and only those', () => {
    const read = uiPasses(
      hits(
        ['block', 10],
        ['end', 40],
        ['pass', 100],
        ['block', 110],
        ['end', 410],
        ['pop', 420],
        ['pass', 1000],
        ['pop', 1030],
        ['block', 1100],
        ['end', 1400],
      ),
    );
    expect(read).toEqual({ instructions: [20, 30], gaps: [900], blocks: [30, 300, 300] });
  });

  test('counts a nested entry as part of the outer interrupt', () => {
    const read = uiPasses(hits(['pass', 0], ['block', 10], ['block', 20], ['end', 50], ['end', 100], ['pop', 120]));
    expect(read).toEqual({ instructions: [], gaps: [], blocks: [90] });
    // a later return shows that the recording still holds every interrupt of the pass
    const later = uiPasses(
      hits(
        ['pass', 0],
        ['block', 10],
        ['block', 20],
        ['end', 50],
        ['end', 100],
        ['pop', 120],
        ['block', 200],
        ['end', 260],
      ),
    );
    expect(later).toEqual({ instructions: [30], gaps: [], blocks: [90, 60] });
  });

  test('ignores the return of an interrupt that the recording begins inside', () => {
    const read = uiPasses(hits(['end', 50], ['pass', 100], ['pop', 130], ['block', 200], ['end', 500]));
    expect(read).toEqual({ instructions: [30], gaps: [], blocks: [300] });
  });

  test('leaves out a pass that the recording ends inside an interrupt of', () => {
    const read = uiPasses(
      hits(['pass', 0], ['pop', 30], ['block', 40], ['end', 60], ['pass', 100], ['block', 110], ['pop', 500]),
    );
    expect(read).toEqual({ instructions: [30], gaps: [], blocks: [20] });
  });

  test('counts no pass in a recording without an interrupt', () => {
    expect(uiPasses(hits(['pass', 0], ['pop', 30]))).toEqual({
      instructions: [],
      gaps: [],
      blocks: [],
    });
  });

  test('ends a pass at the pop of its own task', () => {
    const read = uiPasses(hits(['pass', 0], ['pop', 10, 2], ['pop', 30], ['block', 40], ['end', 60]));
    expect(read.instructions).toEqual([30]);
  });
});
