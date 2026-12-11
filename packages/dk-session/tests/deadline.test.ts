// The deadline of a bulk wait counts forward movement of its clock only.
import { describe, expect, test } from 'vitest';
import { deadline } from '../src/deadline.ts';
import type { Clock } from '../src/waits.ts';

function clockAt(readings: number[]): Clock {
  let i = 0;
  return { now: async () => readings[Math.min(i++, readings.length - 1)]!, pause: async () => {} };
}

describe('deadline', () => {
  test('counts down by the clock', async () => {
    const d = await deadline(clockAt([100, 130, 160]), 50, 'wait');
    expect(await d.left()).toBe(20);
    expect(await d.left()).toBe(-10);
  });

  test('a clock that drops mid-wait (restore) does not extend the deadline', async () => {
    const d = await deadline(clockAt([1000, 1030, 5, 25]), 50, 'wait');
    expect(await d.left()).toBe(20);
    expect(await d.left(), 'the drop adds nothing').toBe(20);
    expect(await d.left(), 'then 20 ms move on from the new base').toBe(0);
  });
});
