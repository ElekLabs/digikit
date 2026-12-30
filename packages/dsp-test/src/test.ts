// What a test file is: a name and a list of checks and plays, made for one module.
import { BLOCKS_PER_SECOND, bounds, type OutputCheck } from './check.ts';
import type { Module, Parameter } from './module.ts';
import { courseOf, TIMING, type Movement } from './movement.ts';
import type { Case, Expect, SignalCheck, Sound } from './plan.ts';
import { seconds } from './units.ts';

export interface TestContext {
  module: Module;
  /** The short run: fewer sounds and movements. */
  quick: boolean;
}

/** A case that a test file lists. */
export interface Listed {
  toCase(module: Module): Case;
}

export interface DspTest {
  name: string;
  cases(context: TestContext): Listed[];
}

export function dspTest(name: string, cases: (context: TestContext) => Listed[]): DspTest {
  return { name, cases };
}

const listed = (toCase: Listed['toCase']): Listed => ({ toCase });

/** Checks that move no knob. */
export const check = (_module: Module) => ({
  expect(...expect: Expect[]): Listed {
    const checked = bounds('check', expect);
    return listed(() => ({ kind: 'check', expect: checked }));
  },
});

interface Moving {
  expect(...expect: Expect[]): Listed;
}

interface Playing extends Listed {
  expect(...checks: OutputCheck[]): Playing;
  named(name: string): Playing;
}

/** The sounds of a case and what is set for them. Each step makes a new one, so that two cases can start from one. */
class Play {
  private readonly sounds: Sound[];
  private readonly values: ReadonlyMap<string, number>;
  private readonly length: number | undefined;

  constructor(sounds: Sound[], values: ReadonlyMap<string, number> = new Map(), length?: number) {
    this.sounds = sounds;
    this.values = values;
    this.length = length;
  }

  /** The parameter moves while each sound plays; the parameters that are set keep their values. */
  move(parameter: Parameter, ...movements: Movement[]): Moving {
    if (this.length !== undefined) throw new Error('Leave for() out of a move(): the movements give the length.');
    if (this.values.has(parameter.name)) throw new Error(`${parameter.name} moves: do not set() it too.`);
    const course = courseOf(movements, parameter.stepped);
    return {
      expect: (...expect) => {
        const checked = bounds('move', expect);
        return listed((module) => {
          const values = this.fixed(module);
          return {
            kind: 'move',
            parameter: parameter.name,
            play: this.sounds,
            ...(values.length ? { values } : {}),
            course,
            retrigger: TIMING.retrigger,
            expect: checked,
          };
        });
      },
    };
  }

  /** A fixed value. */
  set(parameter: Parameter, value: number): Play {
    if (!(value >= parameter.min && value <= parameter.max))
      throw new Error(`${value} is outside ${parameter.name}: ${parameter.min} to ${parameter.max}.`);
    if (this.values.has(parameter.name)) throw new Error(`${parameter.name} is set() twice.`);
    return new Play(this.sounds, new Map(this.values).set(parameter.name, value), this.length);
  }

  /** The length of a play with fixed values, such as '1 s'. */
  for(time: string): Play {
    if (this.length !== undefined) throw new Error('for() is given twice.');
    return new Play(this.sounds, this.values, Math.round(seconds(time) * BLOCKS_PER_SECOND));
  }

  expect(...checks: OutputCheck[]): Playing {
    const [sound, ...more] = this.sounds;
    if (!sound || more.length) throw new Error('A play with fixed values takes one sound.');
    if (sound.kind !== 'sine') throw new Error('A play with fixed values takes a sine.');
    const blocks = this.length;
    if (!blocks) throw new Error("A play with fixed values needs a length: for('1 s').");
    const playing = (name: string, built: SignalCheck[]): Playing => ({
      expect: (...next) => playing(name, [...built, ...build(next)]),
      named: (next) => playing(next, built),
      toCase: (module) => ({
        kind: 'play',
        name,
        play: sound,
        values: this.fixed(module),
        seconds: blocks / BLOCKS_PER_SECOND,
        checks: built,
      }),
    });
    const build = (added: OutputCheck[]) => {
      if (!added.length) throw new Error('expect() needs at least one check.');
      return added.map((c) => c.build(blocks));
    };
    return playing('play', build(checks));
  }

  /** The values of the parameters up to the last one set; those before it that are not set keep their default. */
  private fixed(module: Module): number[] {
    const last = module.parameters.findLastIndex((p) => this.values.has(p.name));
    return module.parameters.slice(0, last + 1).map((p) => this.values.get(p.name) ?? p.default);
  }
}

/** Play sounds: with `move` a parameter moves during each, with `set` and `for` one sound plays with fixed values. */
export const play = (...sounds: Sound[]): Play => {
  if (!sounds.length) throw new Error('play() needs a sound.');
  return new Play(sounds);
};
