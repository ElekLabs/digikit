// The one place where a value with a unit is read: '2 s', '62 ms', '-30 dB', '-12 dBFS', '8 Hz', '1 kHz', 'A3', '10 %'.

function number(text: unknown, units: Record<string, number>, what: string): number {
  const match = typeof text === 'string' ? /^([+-]?\d+(?:\.\d+)?) ?([A-Za-z%]+)$/.exec(text) : null;
  const scale = match ? units[match[2]!] : undefined;
  if (!match || scale === undefined)
    throw new Error(`${JSON.stringify(text)} is not ${what}. Write a number and ${Object.keys(units).join(' or ')}.`);
  return Number(match[1]) * scale;
}

export function seconds(text: string): number {
  const value = number(text, { s: 1, ms: 0.001 }, 'a time');
  if (value <= 0) throw new Error(`${JSON.stringify(text)} is not a time: it must be more than 0.`);
  return value;
}

/** A time as a number of DSP blocks of 1/1500 s: '40 blocks', '1 s', '200 ms'. */
export function blocks(text: string): number {
  const value = Math.round(number(text, { blocks: 1, s: 1500, ms: 1.5 }, 'a time'));
  if (value < 0) throw new Error(`${JSON.stringify(text)} is not a time: it must not be less than 0.`);
  return value;
}

export const hertz = (text: string): number => number(text, { Hz: 1, kHz: 1000 }, 'a frequency');
export const decibels = (text: string): number => number(text, { dB: 1 }, 'a level');
export const dbfs = (text: string): number => number(text, { dBFS: 1 }, 'a level in dBFS');
export const cents = (text: string): number => number(text, { cent: 1 }, 'an interval');
export const share = (text: string): number => number(text, { '%': 0.01 }, 'a share');

const SEMITONES: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

/** The MIDI number of a note name: A4 is 69. */
export function midiNote(text: string): number {
  const match = /^([A-G])(#|b)?(-?\d)$/.exec(text);
  const midi = match
    ? 12 * (Number(match[3]) + 1) + SEMITONES[match[1]!]! + (match[2] === '#' ? 1 : match[2] === 'b' ? -1 : 0)
    : NaN;
  if (!(midi >= 0 && midi <= 127)) throw new Error(`${JSON.stringify(text)} is not a note such as A3 or C#4.`);
  return midi;
}
