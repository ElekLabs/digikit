// The bounds on the measured values, and the checks on the output of one play. Each check owns how its bound reads.
import type { Exception, Expect, Level, Measure, SignalCheck } from './plan.ts';
import { dbfs, decibels, hertz, seconds, share } from './units.ts';

/** A check that is not complete: its level comes from `safe`, `clean` or `smooth`. */
export class Bound {
  readonly data: Omit<Expect, 'level'>;

  constructor(data: Omit<Expect, 'level'>) {
    this.data = data;
  }

  private with(more: Partial<Expect>): Bound {
    return new Bound({ ...this.data, ...more });
  }

  /** The bound waits for a decision. */
  provisional(): Bound {
    return this.with({ provisional: true });
  }

  /** Parameters that no stock measurement stands behind the bound for. They are still judged. */
  noReference(...parameters: string[]): Bound {
    if (!movesKnob(this.data.check))
      throw new Error(`noReference() applies to ${MOVING.join(', ')}, not to ${this.data.check}.`);
    return this.with({ noReference: [...(this.data.noReference ?? []), ...parameters] });
  }

  /** A module, or one of its parameters, that the bound does not apply to, and why. */
  except(module: string, reason: string, parameter?: string): Bound {
    if (!reason.trim()) throw new Error(`An exception of ${this.data.check} needs a reason.`);
    if (parameter && !movesKnob(this.data.check))
      throw new Error(`${this.data.check} is of the whole module: leave the parameter out of except().`);
    const exception: Exception = { module, ...(parameter ? { parameter } : {}), reason };
    return this.with({ exempt: [...(this.data.exempt ?? []), exception] });
  }

  /** Passes also when the value is this share of the signal or less, such as '10 %'. */
  orShareUnder(value: string): Bound {
    if (this.data.check !== 'dc') throw new Error(`orShareUnder() applies to dc, not to ${this.data.check}.`);
    return this.with({ minShare: share(value) });
  }
}

/** The measures of a knob while it moves; the others are of the module. */
const MOVING: readonly Measure[] = ['dropout', 'click', 'zipper'];
const movesKnob = (check: Measure) => MOVING.includes(check);

/** The bounds of one case: at least one, each measure once, and only those that the case measures. */
export function bounds(of: 'check' | 'move', expect: Expect[]): Expect[] {
  if (!expect.length) throw new Error('expect() needs at least one bound.');
  const seen = new Set<Measure>();
  for (const { check } of expect) {
    if (movesKnob(check) !== (of === 'move'))
      throw new Error(
        of === 'move'
          ? `${check} is of the whole module: put it in check(module).expect().`
          : `${check} needs a knob that moves: put it in play(...).move(...).expect().`,
      );
    if (seen.has(check)) throw new Error(`expect() has two bounds for ${check}.`);
    seen.add(check);
  }
  return expect;
}

function count(value: number, what: string): number {
  if (!Number.isFinite(value)) throw new Error(`${value} is not ${what}.`);
  return value;
}

const bound = (check: Measure, side: 'atMost' | 'atLeast', value: number, limit: string) =>
  new Bound({ check, [side]: value, limit });

const signed = (value: number) => (value > 0 ? `+${value}` : `${value}`);

/** Failed cases of the shared conformance cases. */
export const conformance = () => ({
  atMost: (cases: number) => bound('conformance', 'atMost', count(cases, 'a count'), `${cases} failed cases`),
});
/** Samples at or over full scale. */
export const clipping = () => ({
  atMost: (samples: number) => bound('clipping', 'atMost', count(samples, 'a count'), `${samples} samples`),
});
export const dc = () => ({
  below: (level: string) => bound('dc', 'atMost', dbfs(level), `${dbfs(level)} dBFS`),
});
/** The time the output lasts after the input ends. */
export const tail = () => ({
  atMost: (time: string) => bound('tail', 'atMost', seconds(time), `${seconds(time)} s`),
});
/** The growth of the level in a long run. */
export const stability = () => ({
  atMost: (growth: string) => bound('stability', 'atMost', decibels(growth), `${signed(decibels(growth))} dB`),
});
export const stereo = () => ({
  atMost: (level: string) => bound('stereo', 'atMost', decibels(level), `${signed(decibels(level))} dB crossfeed`),
});
/** How alike the two outputs are, -1 to 1. */
export const correlation = () => ({
  atLeast: (value: number) => bound('correlation', 'atLeast', count(value, 'a correlation'), value.toFixed(2)),
});
export const dropout = () => ({
  atLeast: (level: string) => bound('dropout', 'atLeast', decibels(level), `${decibels(level)} dB`),
});
export const click = () => ({
  below: (level: string) => bound('click', 'atMost', decibels(level), `${decibels(level)} dB`),
});
export const zipper = () => ({
  below: (level: string) => bound('zipper', 'atMost', decibels(level), `${decibels(level)} dB`),
});

const atLevel =
  (level: Level) =>
  (...listed: Bound[]): Expect[] =>
    listed.map((b) => ({ ...b.data, level }));

export const safe = atLevel('Safe');
export const clean = atLevel('Clean');
export const smooth = atLevel('Smooth');

/** A check on the output of a play, before its length is known. */
export interface OutputCheck {
  /** The check as the rig reads it, for a play of this many blocks. */
  build(blocks: number): SignalCheck;
}

export const BLOCKS_PER_SECOND = 1500;

function blockAt(time: string, blocks: number): number {
  const block = Math.round(seconds(time) * BLOCKS_PER_SECOND);
  if (block >= blocks) throw new Error(`from('${time}') is after the end of the play.`);
  return block;
}

interface Tone extends OutputCheck {
  /** The mirror image of the tone stays under this level, such as '-40 dB'. */
  imageBelow(frequency: string, level: string): Tone;
  from(time: string): Tone;
}

/** A tone in the output: its pitch, its amplitude and how far the amplitude may be off. */
export function tone(frequency: string, is: { level: number; tolerance: number }): Tone {
  const freq = hertz(frequency);
  const make = (image?: { freq: number; db: number }, from?: string): Tone => ({
    imageBelow: (other, level) => {
      const db = decibels(level);
      if (db >= 0) throw new Error(`imageBelow needs a level under 0 dB, not ${level}.`);
      return make({ freq: hertz(other), db: -db }, from);
    },
    from: (time) => make(image, time),
    build: (blocks) => ({
      kind: 'tone',
      freq,
      amp: is.level,
      tol: is.tolerance,
      ...(image ? { image_freq: image.freq, image_db_min: image.db } : {}),
      ...(from ? { skip_blocks: blockAt(from, blocks) } : {}),
    }),
  });
  return make();
}

export const noClip = (limit = 1): OutputCheck => ({ build: () => ({ kind: 'no-clip', limit }) });

interface Peak extends OutputCheck {
  from(time: string): Peak;
}

export function peak(within: { min?: number; max?: number }): Peak {
  if (within.min === undefined && within.max === undefined) throw new Error('peak() needs a min or a max.');
  const make = (from?: string): Peak => ({
    from: make,
    build: (blocks) => ({
      kind: 'peak',
      ...within,
      ...(from ? { blocks: [blockAt(from, blocks), blocks] as [number, number] } : {}),
    }),
  });
  return make();
}
