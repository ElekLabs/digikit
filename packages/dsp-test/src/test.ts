// What a test file is: a name and a list of checks and plays, made for one module.
import { BLOCKS_PER_SECOND, type OutputCheck } from './check.ts';
import type { Module, Parameter } from './module.ts';
import { courseOf, TIMING, type Movement } from './movement.ts';
import type { Case, Expect, Sound } from './plan.ts';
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
  expect: (...expect: Expect[]): Listed => listed(() => ({ kind: 'check', expect })),
});

interface Moving {
  expect(...expect: Expect[]): Listed;
}

interface Playing {
  expect(...checks: OutputCheck[]): Playing & Listed;
  named(name: string): Playing & Listed;
}

class Play {
  private readonly sounds: Sound[];
  private readonly values = new Map<string, number>();
  private length: number | undefined;

  constructor(sounds: Sound[]) {
    this.sounds = sounds;
  }

  /** The parameter moves while each sound plays. */
  move(parameter: Parameter, ...movements: Movement[]): Moving {
    const course = courseOf(movements, parameter.stepped);
    return {
      expect: (...expect) =>
        listed(() => ({
          kind: 'move',
          parameter: parameter.name,
          play: this.sounds,
          course,
          retrigger: TIMING.retrigger,
          expect,
        })),
    };
  }

  /** A fixed value. */
  set(parameter: Parameter, value: number): this {
    if (!(value >= parameter.min && value <= parameter.max))
      throw new Error(`${value} is outside ${parameter.name}: ${parameter.min} to ${parameter.max}.`);
    this.values.set(parameter.name, value);
    return this;
  }

  /** The length of the play, such as '1 s'. */
  for(time: string): this {
    this.length = Math.round(seconds(time) * BLOCKS_PER_SECOND);
    return this;
  }

  expect(...checks: OutputCheck[]): Playing & Listed {
    const [sound, ...more] = this.sounds;
    if (!sound || more.length) throw new Error('A play with fixed values takes one sound.');
    const blocks = this.length;
    if (!blocks) throw new Error("A play with fixed values needs a length: for('1 s').");
    const built = checks.map((c) => c.build(blocks));
    const made = (name: string): Playing & Listed => ({
      expect: (...next) => this.expect(...checks, ...next),
      named: made,
      toCase: (module) => ({
        kind: 'play',
        name,
        play: sound,
        values: this.fixed(module),
        seconds: blocks / BLOCKS_PER_SECOND,
        checks: built,
      }),
    });
    return made('play');
  }

  /** The values of the parameters up to the last one set; those before it that are not set keep their default. */
  private fixed(module: Module): number[] {
    const last = module.parameters.findLastIndex((p) => this.values.has(p.name));
    return module.parameters.slice(0, last + 1).map((p) => this.values.get(p.name) ?? p.default);
  }
}

/** Play sounds: with `move` a parameter moves during each, with `set` one sound plays with fixed values. */
export const play = (...sounds: Sound[]): Play => {
  if (!sounds.length) throw new Error('play() needs a sound.');
  return new Play(sounds);
};
