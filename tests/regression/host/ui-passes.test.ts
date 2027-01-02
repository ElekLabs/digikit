import { expect, test } from 'vitest';
import type { TraceHit } from '../runtime/pc-trace.ts';
import { uiPasses } from '../runtime/ui-passes.ts';

const hits = (...events: [label: string, icount: number, task?: number][]): TraceHit[] =>
  events.map(([label, icount, task = 1]) => ({ label, icount, task, ipl: 0, words: [], stack: [] }));

test('counts the passes that no block interrupt landed in, and those that ran over a whole block', () => {
  const read = uiPasses(
    hits(
      ['pass', 0],
      ['pop', 30],
      ['pass', 100],
      ['block', 110],
      ['pop', 400],
      ['pass', 1000],
      ['block', 1010],
      ['block', 1900],
      ['pop', 2000],
      ['pass', 3000],
      ['pop', 3010, 2],
      ['pop', 3040],
      ['block', 3100],
      // no block follows: not judged
      ['pass', 4000],
      ['pop', 4030],
    ),
  );
  expect(read).toEqual({ instructions: [30, 1000, 40], gaps: [100, 900, 2000] });
});

test('judges no pass in a recording without a block interrupt', () => {
  expect(uiPasses(hits(['pass', 0], ['pop', 30]))).toEqual({ instructions: [], gaps: [] });
});
