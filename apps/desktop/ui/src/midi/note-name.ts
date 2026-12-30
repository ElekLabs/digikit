// The name of a MIDI note.
const NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
/** Note 60 is C4. */
export const noteName = (key: number): string => `${NAMES[key % 12]}${Math.floor(key / 12) - 1}`;
