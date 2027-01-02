import { expect, test } from 'vitest';
import { blockGlide, glideDifferences, valueDifferences } from './choice-glide.ts';

// The smoother's steps as the emulator reads them: a word of the Digitakt II from 768 to 0, a word of the Syntakt from 0 to 768.
const DT2 = [768, 745, 723, 701, 680, 660, 640, 621];
const ST = [0, 23, 45, 67, 88, 108, 128, 147];
const PER_BLOCK = 100;

/** The reads of a glide of `steps` (rest first) beside a word that stands still: the raw word changes at read `taken`, the first step comes `lag` reads after it. */
function reads(steps: number[], taken: number, lag: number): number[][] {
  const first = taken + lag;
  return Array.from({ length: first + PER_BLOCK * steps.length }, (_, n) => {
    const done = n < first ? 0 : Math.min(steps.length - 1, 1 + Math.floor((n - first) / PER_BLOCK));
    return [steps[done]!, 5, n < taken ? 0 : 1];
  });
}
const glide = (steps: number[], taken = 5, lag = 63) => blockGlide(reads(steps, taken, lag), 0, PER_BLOCK, steps.length - 1);

test.each([
  ['the Digitakt II', DT2],
  ['the Syntakt', ST],
])('%s: the same glide is equal, wherever the control change fell in its block', (_, steps) => {
  expect(glide(steps).words[0]).toEqual(steps.slice(1));
  expect(glideDifferences(glide(steps, 5, 63), glide(steps, 91, 27))).toEqual([]);
});

test.each([
  ['the Digitakt II', DT2],
  ['the Syntakt', ST],
])('%s: one wrong word differs', (_, steps) => {
  const wrong = steps.with(4, steps[4]! + 1);
  expect(glideDifferences(glide(steps), glide(wrong))).toEqual([expect.stringContaining('word 0 from 3')]);
  const still = glide(steps);
  expect(glideDifferences(glide(steps), { ...still, words: [still.words[0]!, still.words[1]!.with(4, 6)] })).toEqual([expect.stringContaining('word 1 from 4')]);
});

test.each([
  ['the Digitakt II', DT2],
  ['the Syntakt', ST],
])('%s: a start one block later differs, though the words are the same from the first step', (_, steps) => {
  expect(glideDifferences(glide(steps), glide(steps, 5, 63 + PER_BLOCK))).toEqual(['first step: 0 blocks late without, 1 with']);
});

test.each([
  ['the Digitakt II', DT2],
  ['the Syntakt', ST],
])('%s: a glide with a missing block differs', (_, steps) => {
  const missing = [...steps.toSpliced(4, 1), steps.at(-1)!];
  expect(glideDifferences(glide(steps), glide(missing))).toEqual([expect.stringContaining('word 0 from 3')]);
});

test('by values in turn, two missed reads pass and another value differs', () => {
  expect(valueDifferences([DT2], [DT2.toSpliced(2, 2)])).toEqual([]);
  expect(valueDifferences([DT2], [DT2.map((v, n) => (n > 4 ? v + 1 : v))])).toHaveLength(1);
});
