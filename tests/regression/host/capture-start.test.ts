import { expect, test } from 'vitest';
import { assertSilentStart, BLOCK_SAMPLES } from '../runtime/capture-start.ts';

const capture = (...at: [number, number][]) => {
  const samples = new Float32Array(4 * BLOCK_SAMPLES);
  for (const [i, value] of at) samples[i] = value;
  return samples;
};

test('a capture with a silent first block is taken, whatever sounds after it', () => {
  expect(() => assertSilentStart(capture([BLOCK_SAMPLES, 0.5]), 'note')).not.toThrow();
});

test('a capture that starts in the tail of an earlier note is refused with its level and samples', () => {
  expect(() => assertSilentStart(capture([2, -0.5], [5, 0.25], [200, 1]), 'other')).toThrow(
    /other capture starts in sound: 2 nonzero samples of its first 64 \(2 to 5\), peak 5\.000e-1 \(-6\.0 dBFS\)/,
  );
});

test('a tail far below the onset threshold is refused too', () => {
  expect(() => assertSilentStart(capture([BLOCK_SAMPLES - 1, 3e-7]), 'poked')).toThrow('starts in sound');
});
