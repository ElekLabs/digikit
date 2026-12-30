// How a knob moves. A test file says what moves; the times around a movement are here, the same for every test.
import type { Segment } from './plan.ts';
import { hertz, seconds } from './units.ts';

export type Position = 'min' | 'mid' | 'max';

export type Movement =
  | { kind: 'sweep'; from: number; to: number; seconds: number }
  | { kind: 'jump'; from: number; to: number }
  | { kind: 'wiggle'; hz: number; seconds: number };

/** The times of a course, in seconds. A block of the DSP is 1/1500 s. */
export const TIMING = {
  /** Before the first rest, clear of the onset of the sound. */
  lead: 0.25,
  /** The rest that the movements are compared with: at the start, and after a sweep or a wiggle. */
  rest: 0.5,
  /** After a movement, before it counts as ended: the device smoother (22 ms) is within one step there. */
  settle: 0.25,
  /** Between a rest and a jump, and between the two parts of a move to the middle. */
  beforeJump: 0.062,
  /** After a jump. */
  afterJump: 0.438,
  /** Between the notes of a sound that dies away. */
  retrigger: 0.25,
} as const;

const AT: Record<Position, number> = { min: 0, mid: 0.5, max: 1 };

function position(name: Position): number {
  if (!Object.hasOwn(AT, name)) throw new Error(`${JSON.stringify(name)} is not min, mid or max.`);
  return AT[name];
}

/** A slow movement from one position to another. */
export const sweep = (from: Position, to: Position, time: string): Movement => ({
  kind: 'sweep',
  from: position(from),
  to: position(to),
  seconds: seconds(time),
});

export const jump = (from: Position, to: Position): Movement => ({
  kind: 'jump',
  from: position(from),
  to: position(to),
});

/** A fast movement over the whole range around the middle. */
export function wiggle(rate: string, time: string): Movement {
  return { kind: 'wiggle', hz: hertz(rate), seconds: seconds(time) };
}

/**
 * The course of a knob through `movements`: a rest at the start and after each movement. A knob that is not stepped rests in
 * the middle after its sweeps and jumps, and starts a wiggle there.
 */
export function courseOf(movements: Movement[], stepped: boolean): Segment[] {
  const first = movements[0];
  if (!first) throw new Error('move() needs at least one movement.');
  const course: Segment[] = [];
  let at = first.kind === 'wiggle' ? 0.5 : first.from;
  const hold = (to: number, time: number) => {
    course.push({ kind: 'hold', at: to, seconds: time });
    at = to;
  };
  const rest = (time: number) => course.push({ kind: 'rest', seconds: time });
  let inMiddle = false;
  const toMiddle = () => {
    if (inMiddle || stepped) return;
    hold(at, TIMING.beforeJump);
    hold(0.5, TIMING.settle);
    rest(TIMING.afterJump);
    inMiddle = true;
  };

  hold(at, TIMING.lead);
  rest(TIMING.rest);
  for (const movement of movements) {
    if (movement.kind === 'wiggle') {
      toMiddle();
      course.push({ kind: 'wiggle', hz: movement.hz, seconds: movement.seconds, settle: TIMING.settle });
      at = 0.5;
      rest(TIMING.rest);
    } else if (movement.kind === 'sweep') {
      if (movement.from !== at) hold(movement.from, TIMING.settle);
      course.push({ ...movement, settle: TIMING.settle });
      at = movement.to;
      rest(TIMING.rest);
      inMiddle = false;
    } else {
      hold(movement.from, TIMING.beforeJump);
      course.push({ ...movement, settle: TIMING.settle });
      at = movement.to;
      rest(TIMING.afterJump);
      inMiddle = false;
    }
  }
  toMiddle();
  return course;
}
