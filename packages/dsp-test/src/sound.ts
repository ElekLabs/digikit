// What plays during a case.
import type { FileInput, Sound } from './plan.ts';
import { dbfs, hertz, midiNote } from './units.ts';

/** A sine at a peak level: '-12 dBFS', or an amplitude where 1 is full scale. */
export function sine(frequency: string, level: string | number): Sound {
  const hz = hertz(frequency);
  if (typeof level === 'string') return { kind: 'sine', hz, dbfs: dbfs(level) };
  if (!(level > 0 && level <= 8)) throw new Error(`${level} is not an amplitude: 1 is full scale.`);
  return { kind: 'sine', hz, amp: level };
}

/** A, C and E above 220 Hz. */
export const chord = (): Sound => ({ kind: 'chord' });

/** A note of a machine, such as 'C4'; its velocity is 100 when none is given. */
export const note = (name: string, { velocity }: { velocity?: number } = {}): Extract<Sound, { kind: 'note' }> => ({
  kind: 'note',
  note: midiNote(name),
  ...(velocity === undefined ? {} : { velocity }),
});

/** A sample of a sine at this pitch, for a machine that plays samples. */
export const sineSample = (frequency: string): Sound => ({ kind: 'sineSample', hz: hertz(frequency) });

/** A stored input of an effect, block by block: float32 words, 32 left then 32 right. */
export const recording = (file: string): FileInput => ({ kind: 'recording', file });

/** A square of 997 Hz on the left and random signs on the right, both at this amplitude. */
export const squareAndNoise = (amp: number): FileInput => ({ kind: 'squareNoise', amp });

/** An input in which no two blocks are equal and which has no tone. */
export const unrepeating = (): FileInput => ({ kind: 'unrepeating' });
