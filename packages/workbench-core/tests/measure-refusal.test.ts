import { expect, test } from 'vitest';
import { measureRefusal } from '../src/live/measure-refusal.ts';

test.each([
  [false, false, false, 'This device cannot measure yet.'],
  [false, true, true, 'This device cannot measure yet.'],
  [true, false, false, 'Install the debug module to measure.'],
  [true, true, false, 'Measuring needs one more file.'],
  [true, true, true, undefined],
])('capable %s, debug module %s, service %s', (capable, debugModule, service, refusal) => {
  expect(measureRefusal({ capable, debugModule, service })).toBe(refusal);
});
