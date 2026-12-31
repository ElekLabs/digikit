// The checks on the output of a play with fixed values. Each owns how the rig reads it.
import type { Channel, SignalCheck } from './plan.ts';
import { blocks, cents, decibels, hertz, midiNote } from './units.ts';

/** Where in the case a check looks: the blocks from `from` to `until`, on one channel or on every channel. */
interface Window {
  from?: string;
  until?: string;
  channel?: Channel;
}

type Build = (window: { blocks?: [number, number]; channel?: Channel }) => SignalCheck;

/** What a check cannot be asked: a shorter play, or a narrower look. */
interface Limits {
  name: string;
  /** the fewest blocks of a play that the rig can measure it on */
  shortest: number;
  /** it takes no from() and until() */
  wholePlay?: boolean;
  /** it takes no on() */
  bothChannels?: boolean;
}

/** steady() compares windows of 400 blocks over the play: two of them must not overlap. */
const STEADY_BLOCKS = 800;

/** A check on the output of a play, before its length is known. */
export class OutputCheck {
  private readonly make: Build;
  private readonly window: Window;
  private readonly limits: Limits | undefined;

  constructor(make: Build, window: Window = {}, limits?: Limits) {
    this.make = make;
    this.window = window;
    this.limits = limits;
  }

  protected with(window: Window): this {
    const Kind = this.constructor as new (make: Build, window: Window, limits?: Limits) => this;
    return new Kind(this.make, { ...this.window, ...window }, this.limits);
  }

  /** The check starts here, such as '200 ms' or '300 blocks'. */
  from(time: string): this {
    return this.with({ from: time });
  }

  /** The check ends before this time. */
  until(time: string): this {
    return this.with({ until: time });
  }

  /** The check looks at one block: the block that starts at this time. */
  at(time: string): this {
    return this.with({ from: time, until: `${blocks(time) + 1} blocks` });
  }

  /** The claim is about one channel. Without it, a check holds on every channel. */
  on(channel: Channel): this {
    return this.with({ channel });
  }

  /** The check as the rig reads it, for a play of this many blocks. */
  build(length: number): SignalCheck {
    const { from, until, channel } = this.window;
    if (this.limits) {
      const { name, shortest, wholePlay, bothChannels } = this.limits;
      if (wholePlay && (from !== undefined || until !== undefined))
        throw new Error(`${name} is of the whole play: leave from() and until() out.`);
      if (bothChannels && channel) throw new Error(`${name} is of both channels: leave on() out.`);
      if (length < shortest) throw new Error(`${name} needs a play of at least ${shortest} blocks, not ${length}.`);
    }
    const first = from === undefined ? 0 : blocks(from);
    const end = until === undefined ? length : blocks(until);
    if (first >= length) throw new Error(`from('${from}') is after the end of the play.`);
    if (end > length || end <= first) throw new Error(`until('${until}') is not after from() and in the play.`);
    return this.make({
      ...(from === undefined && until === undefined ? {} : { blocks: [first, end] as [number, number] }),
      ...(channel ? { channel } : {}),
    });
  }
}

interface ToneIs {
  level: number;
  tolerance: number;
}

interface Image {
  freq: number;
  db: number;
}

/** A tone at one frequency, fitted to the output. */
class Tone extends OutputCheck {
  private readonly freq: number;
  private readonly is: ToneIs;
  private readonly image: Image | undefined;
  private readonly looks: Window;

  constructor(freq: number, is: ToneIs, image?: Image, looks: Window = {}) {
    super(
      (window) => ({
        kind: 'tone-fit',
        freq,
        amp: is.level,
        tol: is.tolerance,
        ...(image ? { image_freq: image.freq, image_db_min: image.db } : {}),
        ...window,
      }),
      looks,
    );
    this.freq = freq;
    this.is = is;
    this.image = image;
    this.looks = looks;
  }

  protected override with(window: Window): this {
    return new Tone(this.freq, this.is, this.image, { ...this.looks, ...window }) as this;
  }

  /** The mirror image of the tone stays under this level, such as '-40 dB'. */
  imageBelow(frequency: string, level: string): Tone {
    const db = decibels(level);
    if (db >= 0) throw new Error(`imageBelow needs a level under 0 dB, not ${level}.`);
    return new Tone(this.freq, this.is, { freq: hertz(frequency), db: -db }, this.looks);
  }

  /** The tone keeps its level and its phase over the whole play. */
  steady(within: { level: number; phase: number }): OutputCheck {
    if (this.looks.from !== undefined || this.looks.until !== undefined || this.image)
      throw new Error('steady() is of the whole play: leave from(), until() and imageBelow() out.');
    const { freq, is } = this;
    return new OutputCheck(
      (window) => ({
        kind: 'tone-stable',
        freq,
        amp: is.level,
        tol: is.tolerance,
        amp_spread: within.level,
        phase_drift: within.phase,
        ...window,
      }),
      this.looks,
      { name: 'steady()', shortest: STEADY_BLOCKS, wholePlay: true },
    );
  }
}

/** A tone in the output: its pitch, its amplitude and how far the amplitude may be off. An amplitude of 0: no tone. */
export const tone = (frequency: string, is: ToneIs): Tone => new Tone(hertz(frequency), is);

export function peak(within: { min?: number; max?: number }): OutputCheck {
  if (within.min === undefined && within.max === undefined) throw new Error('peak() needs a min or a max.');
  return new OutputCheck((window) => ({ kind: 'peak', ...within, ...window }));
}

export const silence = (): OutputCheck => peak({ max: 0 });

/**
 * The output is the stored table of float32 words. Without `within` it is equal bit for bit. A name that does not end in
 * `.f32` is a table for each channel of a machine's voice: `name-l.f32`, and `name-r.f32` on a voice that has two.
 */
export const matches = (file: string, { within = 0 }: { within?: number } = {}): OutputCheck =>
  new OutputCheck((window) => ({ kind: 'matches-table', file, atol: within, ...window }));

/** The output is the input times `gain`. `within` is a share of the peak; 0 means bit for bit. */
export const inputTimes = (gain: number, { within = 2 ** -20 }: { within?: number } = {}): OutputCheck =>
  new OutputCheck((window) => ({ kind: 'scales-input', gain, rel_peak: within, ...window }));

/** The two channels of the output are equal. */
export const sameChannels = (): OutputCheck => new OutputCheck((window) => ({ kind: 'same-channels', ...window }));

/** The most instructions a block takes: the first block, the last (`idle`) or every block after the first. */
export const instructions = (is: { atMost: number; of: 'first' | 'idle' | 'steady' }): OutputCheck =>
  new OutputCheck(
    () => ({ kind: 'instructions', of: is.of, max: is.atMost }),
    {},
    // the steady blocks are those after the first
    { name: 'instructions()', shortest: is.of === 'steady' ? 2 : 1, wholePlay: true, bothChannels: true },
  );

/** The peak and the RMS level of the output are both this. */
export const level = (value: number, { tolerance }: { tolerance: number }): OutputCheck =>
  new OutputCheck((window) => ({ kind: 'level', amp: value, tol: tolerance, ...window }));

/** The output is what the stored pin of this case says, within the pin's tolerances. A command writes the pin. */
export const unchanged = (): OutputCheck => new OutputCheck((window) => ({ kind: 'same-as', ...window }));

/** The blocks that the check looks at are equal to as many blocks from `time` on, bit for bit. */
export const repeats = (time: string): OutputCheck => compared('repeats', time);

/** The blocks that the check looks at are not equal to as many blocks from `time` on. */
export const differsFrom = (time: string): OutputCheck => compared('differs', time);

function compared(kind: 'differs' | 'repeats', time: string): OutputCheck {
  const other = blocks(time);
  return new OutputCheck((window) => {
    if (!window.blocks) throw new Error(`${kind}: give from() or at(), the part that is compared.`);
    const [first, end] = window.blocks;
    return { kind, other: [other, other + end - first], ...window };
  });
}

/** The voice ends after `after` and at `by` at the latest, and clears its flags. */
export const voiceEnds = ({ after = '0 blocks', by }: { after?: string; by: string }): OutputCheck =>
  new OutputCheck(
    () => ({ kind: 'voice-ends', after: blocks(after), within: blocks(by) }),
    {},
    { name: 'voiceEnds()', shortest: 1, wholePlay: true, bothChannels: true },
  );

/** The next frame that the voice reads from its sample, after the block that at() names. */
export const readFrame = (frame: number): OutputCheck =>
  new OutputCheck((window) => {
    if (!window.blocks) throw new Error('readFrame() needs at(): the block after which the voice is asked.');
    return { kind: 'cursor', index: 2, equals: frame, ...window };
  });

/** The position that the voice publishes for the screen, after each block that the check looks at. */
export const playhead = () => {
  const is = (value: 'reading' | 'off', slot?: number) =>
    new OutputCheck((window) => ({ kind: 'playhead', is: value, ...(slot === undefined ? {} : { slot }), ...window }));
  return {
    /** It is the frame the voice reads, of the sample in slot 0. */
    followsReading: () => is('reading'),
    /** As followsReading(), of the sample in this slot. */
    slot: (slot: number) => is('reading', slot),
    off: () => is('off'),
  };
};

/** A pitch of the output: a note such as 'C4', or a frequency. */
class Pitch extends OutputCheck {
  private readonly want: { note: number } | { expect: number };
  private readonly within: number;
  private readonly skip: number | undefined;
  private readonly looks: Window;

  constructor(want: { note: number } | { expect: number }, within: number, skip?: number, looks: Window = {}) {
    super(
      (window) => ({
        kind: 'pitch-hz',
        ...want,
        cents: within,
        ...(skip === undefined ? {} : { skip_periods: skip }),
        ...window,
      }),
      looks,
    );
    this.want = want;
    this.within = within;
    this.skip = skip;
    this.looks = looks;
  }

  protected override with(window: Window): this {
    return new Pitch(this.want, this.within, this.skip, { ...this.looks, ...window }) as this;
  }

  /** The pitch of the first partial alone, after this many periods, such as '4 periods'. */
  firstPartial({ after }: { after: string }): Pitch {
    const periods = /^(\d+) periods$/.exec(after)?.[1];
    if (!periods) throw new Error(`${JSON.stringify(after)} is not a number of periods.`);
    return new Pitch(this.want, this.within, Number(periods), this.looks);
  }
}

export const pitch = (of: string, { within }: { within: string }): Pitch =>
  new Pitch(of.endsWith('Hz') ? { expect: hertz(of) } : { note: midiNote(of) }, cents(within));
