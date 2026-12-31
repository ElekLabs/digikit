// A play of a test file: what sounds, what is set over time, and what is expected. Each step makes a new one, so that two
// cases can start from one.
import { bounds } from './check.ts';
import type { Module, Parameter } from './module.ts';
import type { Event } from './event.ts';
import { courseOf, TIMING, type Movement } from './movement.ts';
import type { OutputCheck } from './output-check.ts';
import type { Expect, FileInput, Input, Load, SignalCheck, Sound, Step } from './plan.ts';
import type { LoadOptions, Sample } from './sample.ts';
import type { Listed } from './test.ts';
import { blocks } from './units.ts';

/** A value that a test file writes to a parameter; a forced one can be outside the knob's range. */
interface Value {
  value: number;
  forced: boolean;
}

/** A span of a play while it is described: the values hold from the spans before it. */
interface Span {
  values: ReadonlyMap<string, Value>;
  /** The names that this span set. */
  set: ReadonlySet<string>;
  mix?: number;
  each?: { name: string; values: number[] };
  event?: Event;
  blocks?: number;
}

/** What a play holds besides its steps. */
interface Setup {
  samples: readonly Load[];
  playheadOn?: number;
  track?: number;
}

const EMPTY: Span = { values: new Map(), set: new Set() };
const BARE: Setup = { samples: [] };

/** The parameter of `name`, with a value the knob can take. */
function parameterFor(module: Module, name: string, { value, forced }: Value): Parameter {
  const parameter = module.parameter(name);
  // the range is of float32 words
  const inside = Math.fround(value) >= parameter.min && Math.fround(value) <= parameter.max;
  if (!Number.isFinite(value) || (!forced && !inside))
    throw new Error(`${value} is outside ${parameter.name}: ${parameter.min} to ${parameter.max}.`);
  return parameter;
}

/** The values of `span` by the index of their parameter. */
function indexed(module: Module, span: Span): Map<number, number> {
  const found = new Map<number, number>();
  for (const [name, value] of span.values) {
    const index = module.parameters.indexOf(parameterFor(module, name, value));
    if (found.has(index)) throw new Error(`${name} is set() twice.`);
    found.set(index, value.value);
  }
  return found;
}

/** The values of the parameters up to the last one set; those before it that are not set keep their default. */
function fixed(module: Module, values: Map<number, number>, upTo = -1): number[] {
  const last = Math.max(upTo, ...values.keys());
  return module.parameters.slice(0, last + 1).map((p, i) => values.get(i) ?? p.default);
}

function stepOf(module: Module, span: Span): Step {
  const values = indexed(module, span);
  const { each } = span;
  const moved = each && { name: each.name, at: module.parameter(each.name) };
  const index = moved ? module.parameters.indexOf(moved.at) : -1;
  if (moved && values.has(index)) throw new Error(`${moved.name} takes a value each block: do not set() it too.`);
  for (const value of each?.values ?? []) parameterFor(module, each!.name, { value, forced: false });
  return {
    blocks: span.blocks!,
    values: fixed(module, values, index),
    ...(span.mix === undefined ? {} : { mix: span.mix }),
    ...(each ? { each: { index, values: each.values } } : {}),
    ...(span.event ? { event: span.event } : {}),
  };
}

const isInput = (played: Sound | FileInput): played is Input =>
  played.kind === 'sine' ||
  played.kind === 'note' ||
  played.kind === 'recording' ||
  played.kind === 'squareNoise' ||
  played.kind === 'unrepeating';
const isSound = (played: Sound | FileInput): played is Sound =>
  played.kind !== 'recording' && played.kind !== 'squareNoise' && played.kind !== 'unrepeating';

/** A table that is named without `.f32` is one for each channel of the voice. */
function perChannel(check: SignalCheck, module: Module): SignalCheck[] {
  if (check.kind !== 'matches-table' || check.file.endsWith('.f32')) return [check];
  if (check.channel) throw new Error(`matches('${check.file}') is of every channel: leave on() out.`);
  const channels = [
    ['left', 'l'],
    ['right', 'r'],
  ] as const;
  return channels
    .slice(0, module.voice.channels)
    .map(([channel, side]) => ({ ...check, file: `${check.file}-${side}.f32`, channel }));
}

interface Moving {
  expect(...expect: Expect[]): Listed;
}

export interface Expected extends Listed {
  expect(...checks: OutputCheck[]): Expected;
  named(name: string): Expected;
  /** The case is not played where `condition` holds, and is reported as not run with the reason. */
  notRunIf(condition: boolean, reason: string): Expected;
}

export class Play {
  private readonly sounds: (Sound | FileInput)[];
  private readonly done: readonly Span[];
  private readonly now: Span;
  private readonly setup: Setup;

  constructor(sounds: (Sound | FileInput)[], done: readonly Span[] = [], now: Span = EMPTY, setup: Setup = BARE) {
    this.sounds = sounds;
    this.done = done;
    this.now = now;
    this.setup = setup;
  }

  private with(now: Partial<Span>): Play {
    return new Play(this.sounds, this.done, { ...this.now, ...now }, this.setup);
  }

  private prepared(setup: Partial<Setup>): Play {
    return new Play(this.sounds, this.done, this.now, { ...this.setup, ...setup });
  }

  /** A sample in a slot of the pool before the first block. */
  load(slot: number, sample: Sample, options: LoadOptions = {}): Play {
    if (this.setup.samples.some((load) => load.slot === slot)) throw new Error(`Slot ${slot} is loaded twice.`);
    return this.prepared({ samples: [...this.setup.samples, { slot, ...sample, ...options }] });
  }

  /** The machine publishes the playhead of the voice of this track. */
  playheadOn(track: number): Play {
    return this.prepared({ playheadOn: track });
  }

  /** The voice is that of this track; without it, of track 0. */
  onTrack(track: number): Play {
    return this.prepared({ track });
  }

  private write(values: Record<string, number>, forced: boolean): Play {
    const next = new Map(this.now.values);
    const set = new Set(this.now.set);
    for (const [name, value] of Object.entries(values)) {
      const key = name.toUpperCase();
      if (set.has(key)) throw new Error(`${name} is set() twice.`);
      set.add(key);
      next.set(key, { value, forced });
    }
    return this.with({ values: next, set });
  }

  /** Values by parameter name, such as `{ SHIFT: 40 }`. */
  set(values: Record<string, number>): Play {
    return this.write(values, false);
  }

  /** A value outside the knob's range, as modulation can send it. */
  force(values: Record<string, number>): Play {
    return this.write(values, true);
  }

  /** The dry/wet mix of an effect, 0 (dry) to 1. The checks then look at the output after the mix. */
  mix(amount: number): Play {
    if (!(amount >= 0 && amount <= 1)) throw new Error(`${amount} is not a mix: 0 to 1.`);
    if (this.now.mix !== undefined) throw new Error('mix() is given twice.');
    return this.with({ mix: amount });
  }

  /** A new value of one parameter in each block; the values give the length of the step. */
  eachBlock(name: string, values: number[]): Play {
    if (this.now.each || this.now.blocks !== undefined) throw new Error('eachBlock() gives the length of the step.');
    if (!values.length) throw new Error('eachBlock() needs values.');
    return this.with({ each: { name, values }, blocks: values.length });
  }

  /** The length of a step, such as '40 blocks' or '1 s'. */
  for(time: string): Play {
    if (this.now.blocks !== undefined) throw new Error('for() is given twice.');
    const length = blocks(time);
    if (!length) throw new Error(`${JSON.stringify(time)} is not a length.`);
    return this.with({ blocks: length });
  }

  /** The next step: the values that are set keep. Without an event a note holds. */
  next(event?: Event): Play {
    if (this.now.blocks === undefined) throw new Error("A step needs a length before next(): for('1 s').");
    const step = { values: this.now.values, set: new Set<string>(), ...(event ? { event } : {}) };
    return new Play(this.sounds, [...this.done, this.now], step, this.setup);
  }

  /** The parameter moves while each sound plays; the parameters that are set keep their values. */
  move(parameter: Parameter, ...movements: Movement[]): Moving {
    if (this.done.length || this.now.blocks !== undefined || this.now.mix !== undefined)
      throw new Error('Leave for(), next() and mix() out of a move(): the movements give the length.');
    if (this.now.set.has(parameter.name.toUpperCase()))
      throw new Error(`${parameter.name} moves: do not set() it too.`);
    const sounds = this.sounds.filter(isSound);
    if (sounds.length !== this.sounds.length) throw new Error('A move() does not take a stored input.');
    if (sounds.some((sound) => sound.kind === 'note' && sound.velocity !== undefined))
      throw new Error('A move() plays its notes at velocity 100: leave the velocity out.');
    const course = courseOf(movements, parameter.stepped);
    return {
      expect: (...expect) => {
        const checked = bounds('move', expect);
        return {
          toCase: (module) => {
            const values = indexed(module, this.now);
            if (values.has(module.parameters.indexOf(module.parameter(parameter.name))))
              throw new Error(`${parameter.name} moves: do not set() it too.`);
            const before = fixed(module, values);
            return {
              kind: 'move',
              parameter: parameter.name,
              play: sounds,
              ...(before.length ? { values: before } : {}),
              course,
              retrigger: TIMING.retrigger,
              expect: checked,
            };
          },
        };
      },
    };
  }

  expect(...checks: OutputCheck[]): Expected {
    const [sound, ...more] = this.sounds;
    if (!sound || more.length) throw new Error('A play with fixed values takes one sound.');
    if (!isInput(sound)) throw new Error('A play with fixed values takes a sine, a note or a stored input.');
    if (this.now.blocks === undefined) throw new Error("A play with fixed values needs a length: for('1 s').");
    const spans = [...this.done, this.now];
    const length = spans.reduce((total, span) => total + span.blocks!, 0);
    const { samples, playheadOn, track } = this.setup;
    const playing = (name: string, built: SignalCheck[], notRun?: string): Expected => ({
      expect: (...next) => playing(name, [...built, ...build(next)], notRun),
      named: (next) => playing(next, built, notRun),
      notRunIf: (condition, reason) => playing(name, built, condition ? reason : notRun),
      toCase: (module) => ({
        kind: 'play',
        name,
        play: sound,
        // a case that is not run may name what the device does not have
        steps: notRun ? [] : spans.map((span) => stepOf(module, span)),
        checks: notRun ? [] : built.flatMap((check) => perChannel(check, module)),
        ...(samples.length ? { samples: [...samples] } : {}),
        ...(playheadOn === undefined ? {} : { playheadOn }),
        ...(track === undefined ? {} : { track }),
        ...(notRun ? { notRun } : {}),
      }),
    });
    const build = (added: OutputCheck[]) => {
      if (!added.length) throw new Error('expect() needs at least one check.');
      return added.map((check) => check.build(length));
    };
    return playing('play', build(checks));
  }
}
