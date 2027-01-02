import { expect, test } from 'vitest';
import { distance } from './capture-distance.ts';
import { idealFrame, tones, type LoopNote } from './loop-ideal.ts';

const RATE = 48000;
/** A note that goes round once: a loop of the second half of the sample, with the longest fade. */
const note: LoopNote = { source: tones(RATE, 9600, 311, 1013), frames: 9600, loop: 0x3f80, xfd: 0x7f00, step: 1 };
const FRAMES = 19200;
const ONSET = 100;
const ideal = (n: number) => idealFrame(note, n);

/** A chain behind the voice: two taps and a delay. `at` gives the note's frame that output `n` carries, or none for silence. */
const captured = (at: (n: number) => number | null) =>
  Float32Array.from({ length: ONSET + FRAMES + 64 }, (_, i) => {
    const sound = (n: number) => {
      const frame = n < 0 ? null : at(n);
      return frame === null ? 0 : ideal(frame);
    };
    return 0.5 * sound(i - ONSET - 3) + 0.2 * sound(i - ONSET - 4);
  });

const worst = (got: Float32Array) => distance(got, ONSET, FRAMES, ideal, { fit: 4800 });

test('a note through an unknown filter and delay is its ideal signal', () => {
  expect(worst(captured((n) => n)).worst).toBeLessThan(-80);
});

test('a block of silence is found where it is', () => {
  const found = worst(captured((n) => (n >= 12000 && n < 12032 ? null : n)));
  expect(found.worst).toBeGreaterThan(-20);
  expect(Math.abs(found.at - 12000)).toBeLessThanOrEqual(960);
});

test('a seam one frame off is nearer to the ideal than a gap, and still far from the note itself', () => {
  const found = worst(captured((n) => (n >= 9600 ? n + 1 : n)));
  expect(found.worst).toBeGreaterThan(-30);
  expect(found.at).toBeGreaterThanOrEqual(8640);
});
