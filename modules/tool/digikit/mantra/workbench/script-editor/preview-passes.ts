/** The passes of a script. Each pass gets the steps that the pass before it returned. */
import { maskOf, type Run } from '@digi/script-lang';

/** Runs one pass of the loaded script. */
export type RunPass = (run: Run) => { steps: string } | { error: string };

export interface PassInputs {
  length: number;
  /** one flag for each step */
  trigs: readonly boolean[];
  params: number[];
}

/** One pass, with the length and the trigs that it ran with. */
export interface Pass {
  /** the picked steps as a string of `x` and `.` */
  steps: string;
  mask: Uint8Array;
  length: number;
  trigs: readonly boolean[];
}

export interface Made {
  /** the number of `pass`, from 0 */
  number: number;
  pass: Pass | undefined;
  /** why a pass could not run, as page text */
  failure?: string;
}

const FAILURES: Record<string, string> = {
  budget: 'the script did too much work',
  'divide-by-zero': 'the script divided by 0',
  index: 'the script used a position outside a list, or added to a full list',
  memory: 'the script used too much memory',
  'read-only': 'the script tried to change ctx.previous or ctx.trigs',
};

export function makePass(run: RunPass, inputs: PassInputs, number: number, previous: string): Made {
  const { length, params, trigs } = inputs;
  const programmed = Array.from({ length }, (_, step) => (trigs[step] ? 'x' : '.')).join('');
  const out = run({ pass: number, length, params, trigs: programmed, previous });
  if ('error' in out) {
    const why = FAILURES[out.error] ?? 'the script could not run';
    return { number, pass: undefined, failure: `Pass ${number + 1} stopped: ${why}.` };
  }
  return { number, pass: { steps: out.steps, mask: maskOf(out.steps), length, trigs } };
}

/** Makes the passes from the first to `number`. If one fails, gives the pass before it and the failure. */
export function passUpTo(run: RunPass, inputs: PassInputs, number: number): Made {
  let last: Made = { number: 0, pass: undefined };
  for (let next = 0; next <= number; next++) {
    const made = makePass(run, inputs, next, last.pass?.steps ?? '');
    if (!made.pass) return { ...last, failure: made.failure };
    last = made;
  }
  return last;
}
