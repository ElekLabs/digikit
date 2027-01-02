// Markers moved again, and a turn, while a short fade runs, for every voice: the output must not jump. The sample is a sine
// of 64 frames and each loop is one period long, so no seam of a loop is a step; the loops differ in phase. A forward loop
// moves up and a reverse one down: where the next pass begins is taken at once, and a loop between the two places would have
// a seam that is a step by itself.
import type { Case, Knobs } from './sweep-cases.ts';

const PERIOD = 64; // two blocks: the next round of a loop falls into the fade of the last
export const FRAMES = 3200;
export const SINE = Array.from({ length: FRAMES }, (_, n) => Math.round(16000 * Math.sin((2 * Math.PI * n) / PERIOD)));

/** The largest step between two output values of the sine is 0.2 x 2 pi / 64 = 0.02; a hard cut is many times that. */
const MAX_STEP = 0.03;

const word = (frame: number): number => Math.ceil((frame * 32512) / FRAMES);
const loop = (start: number, play: number): Knobs => ({ start: word(start), end: word(start + PERIOD), loop: 0, xfd: 0, play: play << 8, pitch: 16384 });

const LOW = 192;
const MIDDLE = 1040; // a quarter of a period on
const HIGH = 2080; // half a period on
const FWD_LOOP = 2;
const REV_LOOP = 1;
const MOVED_AT = 8; // the block of the first move

/** For every delay of the second change, so that one of them falls into the fade whenever the first one starts it. */
export function jumpCases(): { name: string; case: Case }[] {
  const delays = Array.from({ length: 10 }, (_, d) => d + 1);
  const twice = (name: string, from: number, play: number, first: Knobs, second: Knobs) =>
    delays.map((d) => ({
      name: `${name}, ${d} blocks apart`,
      case: {
        frames: FRAMES,
        channels: 1 as const,
        knobs: loop(from, play),
        moves: [
          { block: MOVED_AT, knobs: first },
          { block: MOVED_AT + d, knobs: second },
        ],
        blocks: 40,
      },
    }));
  return [
    ...twice('a forward loop moved out of its pass twice', LOW, FWD_LOOP, loop(MIDDLE, FWD_LOOP), loop(HIGH, FWD_LOOP)),
    ...twice('a reverse loop moved out of its pass twice', HIGH, REV_LOOP, loop(MIDDLE, REV_LOOP), loop(LOW, REV_LOOP)),
    ...twice('a loop turned, then moved out of its pass', HIGH, FWD_LOOP, loop(HIGH, REV_LOOP), loop(LOW, REV_LOOP)),
  ];
}

/** The largest step between two neighbouring values. */
function largestStep(values: readonly number[]): number {
  return values.reduce((max, v, n) => (n ? Math.max(max, Math.abs(v - values[n - 1]!)) : max), 0);
}

/** The sine has a peak of 0.2 in the output and is still there in its last period. */
const LOUD = 0.15;

/** What is wrong with the output of a case: a jump, or silence, which has no jump either. */
export function faultOf(values: readonly number[]): string | undefined {
  const step = largestStep(values);
  if (!(step <= MAX_STEP)) return `a step of ${step.toFixed(3)}`;
  const peak = values.slice(-PERIOD).reduce((max, v) => Math.max(max, Math.abs(v)), 0);
  return peak >= LOUD ? undefined : `silent at the end, peak ${peak.toFixed(3)}`;
}
