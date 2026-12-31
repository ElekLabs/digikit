// What a test file is: a name and a list of checks and plays, made for one module.
import { bounds } from './check.ts';
import type { Module } from './module.ts';
import type { Case, Expect, FileInput, Sound } from './plan.ts';
import { Play } from './play.ts';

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

/** Play sounds: with `move` a parameter moves during each, with `set` and `for` one sound plays with values that the file fixes. */
export const play = (...sounds: (Sound | FileInput)[]): Play => {
  if (!sounds.length) throw new Error('play() needs a sound.');
  return new Play(sounds);
};
