// The words that the test files of SHOT share: the sample slots and knobs of its voice.
import { note, pcm, play, type Module, type PoolState, type Sample, type OutputCheck } from '@digi/dsp-test';

/** The test sample: a different signal in each channel. */
export const PAIR = pcm('ref/pcm-1-2.i16', { frames: 200 });
/** A second one, as mono or stereo. */
export const OTHER = pcm('ref/pcm-3-4.i16', { frames: 200 });
export const OTHER_MONO = pcm('ref/pcm-3-4.i16', { frames: 200, channels: 1 });
export const TONE = pcm('ref/gen-tone-6400.i16', { frames: 6400 });

/** The knobs as a case sets them; `PITCH` is 64 at the played note. */
export interface Knobs {
  SMP?: number;
  START?: number;
  END?: number;
  PLAY?: number;
  PITCH?: number;
  LOOP?: number;
  XFD?: number;
}

type Partly = { [K in keyof Knobs]: Knobs[K] | undefined };

export function shot(module: Module) {
  const pitch = module.parameter('PITCH');
  const mono = module.voice.channels === 1;
  return {
    mono,
    /** The PITCH value of a step of semitones: the TUNE of the device has one unit each, the knob of the module 3/8. */
    semitones: (step: number) => Math.round((64 + (pitch.stockTune ? step : step / 0.375)) * 256) / 256,
    /**
     * A note on the sample in `slot`, played forward from its first frame to its last. `knobs` replaces these values; a
     * knob that is `undefined` is not set.
     */
    play(
      sample: Sample = PAIR,
      {
        at = 'C4',
        velocity,
        slot = 0,
        state,
        followedBy,
        knobs = {},
      }: {
        at?: string;
        velocity?: number;
        slot?: number;
        state?: PoolState;
        followedBy?: Sample;
        knobs?: Partly;
      } = {},
    ) {
      const all: Record<string, number | undefined> = { SMP: slot, START: 0, END: 127, PLAY: 3, PITCH: 64, ...knobs };
      const { SMP, ...rest } = Object.fromEntries(
        Object.entries(all).filter((entry): entry is [string, number] => entry[1] !== undefined),
      );
      return (
        play(note(at, velocity === undefined ? {} : { velocity }))
          .load(slot, sample, { ...(state ? { state } : {}), ...(followedBy ? { followedBy } : {}) })
          .set(rest)
          // a slot over the knob's range comes from modulation
          .force(SMP === undefined ? {} : { SMP })
      );
    },
    /** A check of the right channel, which only a voice with two channels has. */
    stereo: (...checks: OutputCheck[]) => (mono ? [] : checks),
  };
}
