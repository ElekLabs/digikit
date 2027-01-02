import { expect, test } from 'vitest';
import { loadLine } from '../src/path/load-line.ts';

const costs = { ofBlock: true, boxes: new Map(), shared: [], inBoxes: 30, notInBoxes: 12 };

test('without a capture the line says what the target can do', () => {
  expect(loadLine({ targetCounts: true, targetRunsRelease: true })).toEqual({
    total: 'Total load: not measured.',
    facts: ['Record a profile to see the load.'],
  });
  expect(loadLine({ targetCounts: false, targetRunsRelease: true }).total).toBe('Load: not measured on a device yet.');
  // no record of another release, and none without a target, would give numbers here
  expect(loadLine({ targetCounts: true, targetRunsRelease: false }).facts).toEqual([]);
  expect(loadLine({ targetRunsRelease: false })).toEqual({ total: 'Total load: not measured.', facts: [] });
});

test('a capture gives the total and where it is from, and another release says where the picture was checked', () => {
  const line = loadLine({ takenAt: 0, costs, targetRunsRelease: true, checkedOn: '1.17' });
  expect(line.total).toBe('Total load, all tracks: 42.0 %.');
  expect(line.facts).toEqual([
    expect.stringMatching(/^From capture, \d\d:\d\d\.$/),
    '12 % elsewhere',
    'Checked on OS 1.17.',
  ]);
  const uncalibrated = { ...costs, ofBlock: false };
  expect(loadLine({ takenAt: 0, costs: uncalibrated, targetRunsRelease: true }).total).toBe(
    'Share of the measured load, all tracks.',
  );
});
