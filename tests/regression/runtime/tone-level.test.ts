import { expect, test } from 'vitest';
import { withinDbOfPeak } from './tone-level.ts';

test('withinDbOfPeak: -40 dB is a hundredth of the peak, and nothing is within any range of a zero peak', () => {
  expect(withinDbOfPeak(0.0101, 1, 40)).toBe(true);
  expect(withinDbOfPeak(0.0099, 1, 40)).toBe(false);
  expect(withinDbOfPeak(0, 0, 40)).toBe(false);
});
