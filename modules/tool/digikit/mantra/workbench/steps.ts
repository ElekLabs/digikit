/** The steps of one pass shown to the eye and to a screen reader. */

/** The steps of one row: one bar of sixteenths. */
export const STEPS_PER_ROW = 16;
/** Steps in a beat: the page leaves a gap after each. */
export const STEPS_PER_BEAT = 4;
/** The longest a track can be. */
export const MAX_LENGTH = 128;

/** `plays`: a trig that the generator picks. `rests`: a trig that it leaves out. `empty`: no trig. */
export type StepState = 'plays' | 'rests' | 'empty';

/** A generator cannot add a trig, so a picked step with no trig stays silent. */
export function stepState(trig: boolean, picked: boolean): StepState {
  if (!trig) return 'empty';
  return picked ? 'plays' : 'rests';
}

/** True when bit `step` of `mask` is set. A step past the end of `mask` is set. */
export function inMask(mask: Uint8Array, step: number): boolean {
  const byte = mask[step >> 3];
  return byte === undefined ? true : ((byte >> (step & 7)) & 1) === 1;
}

/** The steps (counted from 1) of the first `length` steps that are set in `mask`. */
export function stepsIn(mask: Uint8Array, length: number): number[] {
  const out: number[] = [];
  for (let step = 0; step < length; step++) if (inMask(mask, step)) out.push(step + 1);
  return out;
}

export const NO_TRIGS = 'This track has no trigs to play.';

function countText(playing: number, trigs: number): string {
  if (playing === 0) return 'no trig plays';
  if (playing === trigs && trigs > 1) return `all ${trigs} trigs play`;
  return `${playing} of ${trigs} ${trigs === 1 ? 'trig' : 'trigs'} ${playing === 1 ? 'plays' : 'play'}`;
}

/** What a screen reader says of one pass: "Now: 2 of 4 trigs play: 1, 13". */
export function passText(name: string, mask: Uint8Array, trigs: Uint8Array, length: number): string {
  const trigged = stepsIn(trigs, length);
  const playing = trigged.filter((step) => inMask(mask, step - 1));
  const list = playing.length > 0 && playing.length < trigged.length ? `: ${playing.join(', ')}` : '';
  return `${name}: ${countText(playing.length, trigged.length)}${list}`;
}

/** What a screen reader says of the strip of the first `length` steps in the track list. */
export function stripText(mask: Uint8Array, trigs: Uint8Array, length: number): string {
  const trigged = stepsIn(trigs, length);
  if (stepsIn(trigs, MAX_LENGTH).length === 0) return NO_TRIGS;
  if (trigged.length === 0) return `Playing now: no trig to play in the first ${length} steps`;
  return `Playing now: ${countText(trigged.filter((step) => inMask(mask, step - 1)).length, trigged.length)}`;
}

/** The steps of a track's strip: its length, at most a bar. A bar when unknown. */
export function stripSteps(length: number | undefined): number[] {
  return Array.from({ length: length ? Math.min(STEPS_PER_ROW, length) : STEPS_PER_ROW }, (_, i) => i);
}

/** The row names of the next passes: "Now", "+1", "+2"... */
export function passName(index: number): string {
  return index === 0 ? 'Now' : `+${index}`;
}

/** The steps of one pass split into rows of a bar each, as step numbers from 0. */
export function rowsOf(length: number): number[][] {
  const rows: number[][] = [];
  for (let first = 0; first < length; first += STEPS_PER_ROW) {
    rows.push(Array.from({ length: Math.min(STEPS_PER_ROW, length - first) }, (_, i) => first + i));
  }
  return rows;
}
