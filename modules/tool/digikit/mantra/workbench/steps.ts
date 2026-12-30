/** The steps of one pass shown to the eye and to a screen reader. */

/** The steps a track draws and shows in a row before it wraps: one bar of sixteenths. */
export const STEPS_PER_ROW = 16;
/** Steps in a beat: the page leaves a gap after each. */
export const STEPS_PER_BEAT = 4;
/** The longest a track can be. */
export const MAX_LENGTH = 128;

/** True when step `step` plays: bit `step % 8` of byte `step / 8`. A mask shorter than the step reads as playing (the device's meaning of "no mask"). */
export function plays(mask: Uint8Array, step: number): boolean {
  const byte = mask[step >> 3];
  return byte === undefined ? true : ((byte >> (step & 7)) & 1) === 1;
}

/** The steps (counted from 1) of the first `length` steps that play. */
export function playingSteps(mask: Uint8Array, length: number): number[] {
  const out: number[] = [];
  for (let step = 0; step < length; step++) if (plays(mask, step)) out.push(step + 1);
  return out;
}

/** What a screen reader says of one pass: "Now: 3 of 16 steps play: 1, 5, 9". */
export function passText(name: string, mask: Uint8Array, length: number): string {
  const steps = playingSteps(mask, length);
  if (steps.length === length) return `${name}: all ${length} steps play`;
  if (steps.length === 0) return `${name}: no step plays`;
  return `${name}: ${steps.length} of ${length} steps play: ${steps.join(', ')}`;
}

/** What a screen reader says of the strip in the track list: "Playing now: 6 of 12 steps". */
export function stripText(mask: Uint8Array, length: number): string {
  const count = playingSteps(mask, length).length;
  if (count === length) return `Playing now: all ${length} steps`;
  if (count === 0) return 'Playing now: no step';
  return `Playing now: ${count} of ${length} steps`;
}

/** The steps the strip of a track draws: those of its length (a bar at most), a bar when the length is not known. */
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
