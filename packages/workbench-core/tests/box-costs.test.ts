import { expect, test } from 'vitest';
import { boxCosts, boxLoad } from '../src/path/box-costs.ts';
import type { StageReport } from '../src/profile/stage-table.ts';

const count = (share: number, pct?: number) => ({ self_count: share, share, pct_of_block: pct });

test('a shared sum is shown once and is never divided over its boxes', () => {
  const report: StageReport = {
    rows: [
      { stage: 'voice', part: 'driver', nodes: ['a', 'b'], ...count(30) },
      { stage: 'voice', part: 'engine', nodes: ['a'], ...count(20) },
      { stage: 'voice', part: 'more', nodes: ['a'], ...count(5) },
      { stage: 'voice', part: 'tail', nodes: ['a', 'b'], ...count(10) },
      { stage: 'voice', part: 'frame', outside: 'no step of the sound', ...count(15) },
    ],
    unassigned: count(20),
    total: count(100),
  };
  const costs = boxCosts(report);
  expect([...costs.boxes]).toEqual([['a', 25]]);
  expect(['a', 'b', 'c'].map((id) => boxLoad(costs, id))).toEqual(['25.0 % + shared', 'Shared', undefined]);
  expect(costs.shared).toEqual([{ nodes: ['a', 'b'], value: 40 }]);
  expect([costs.inBoxes, costs.notInBoxes, costs.ofBlock]).toEqual([65, 35, false]);
});

test('with a calibration the values are percent of a block', () => {
  const costs = boxCosts({
    rows: [{ stage: 'voice', part: 'engine', nodes: ['a'], ...count(50, 12) }],
    unassigned: count(50, 8),
    total: count(100, 20),
  });
  expect([costs.ofBlock, costs.boxes.get('a'), costs.notInBoxes]).toEqual([true, 12, 8]);
});
