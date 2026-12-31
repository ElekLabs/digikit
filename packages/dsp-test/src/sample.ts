// A sample of the pool that a machine plays: what `load()` of a play publishes before its first block.

/** A file of int16 words beside the test file: the left plane, then the right one (none for mono). */
export interface Sample {
  file: string;
  frames: number;
  rate: number;
  channels: 1 | 2;
}

/** An entry of the pool that no voice can play, as the firmware can leave one. */
export type PoolState = 'not ready' | 'closed' | 'bad format' | 'empty';

export interface LoadOptions {
  state?: PoolState;
  /** A sample that the pool stores directly after this one, in the next slot: a marker that the voice must not read. */
  followedBy?: Sample;
}

export const pcm = (
  file: string,
  { frames, rate = 48000, channels = 2 }: { frames: number; rate?: number; channels?: 1 | 2 },
): Sample => ({ file, frames, rate, channels });
