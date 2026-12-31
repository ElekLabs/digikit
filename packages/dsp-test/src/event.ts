// What happens to a voice at the start of the next step of a play.

export type Event =
  | { kind: 'note'; note: number; velocity?: number }
  | { kind: 'strike' }
  | { kind: 'release' }
  | { kind: 'voiceOff' }
  | { kind: 'replaced'; slot: number };

/** The same note again. */
export const strike = (): Event => ({ kind: 'strike' });
/** The gate goes down and stays down. */
export const release = (): Event => ({ kind: 'release' });
/** The voice is free: the firmware stops it with no release. */
export const voiceOff = (): Event => ({ kind: 'voiceOff' });
/** The sample of this pool slot is replaced under the voice. */
export const replaced = (slot: number): Event => ({ kind: 'replaced', slot });
