/**
 * The most a run of a program can use on a track of `length` steps. Every word counts once for each turn of the loops around it, a call
 * adds what the called function uses, and both sides of an `if` count: an upper bound, not a measure. It reads the emitted words with
 * the maxima from the checker, so no model of the emitter's choices is written twice. There is no recursion, so the calls form no cycle.
 */
import type { Compiled, CompiledFn } from './emitter/compiled.ts';
import { OP_CODE } from './gen/isa.ts';

export interface WorstCase {
  instructions: number;
  /** loop turns and calls, what a run's budget counts */
  turns: number;
  /** calls inside calls */
  depth: number;
  /** words of the register stack */
  registers: number;
  /** words of the list memory */
  lists: number;
}

export function worstCase(program: Compiled, length: number): WorstCase {
  const known = new Map<number, WorstCase>();
  const of = (index: number): WorstCase => {
    let worst = known.get(index);
    if (!worst) known.set(index, (worst = ofFunction(program.fns[index]!, length, of)));
    return worst;
  };
  const entry = of(program.entry);
  // a run starts with the previous pass and the trigs as lists of the track's length
  return { ...entry, lists: entry.lists + 2 * (2 + length) };
}

function ofFunction(fn: CompiledFn, length: number, of: (index: number) => WorstCase): WorstCase {
  /** how often the word at `at` runs, or the body of the loop `not` is entered */
  const times = (at: number, not?: CompiledFn['loops'][number]) =>
    fn.loops.reduce((n, loop) => (loop !== not && at >= loop.start && at <= loop.end ? n * loop.turns : n), 1);
  const items = new Map(fn.lists.map((list) => [list.at, list.items]));
  const worst: WorstCase = { instructions: 0, turns: 0, depth: 0, registers: fn.nregs, lists: 0 };

  fn.code.forEach((word, at) => {
    const run = times(at);
    worst.instructions += run;
    const op = word >>> 24;
    // a list takes its items and two words of header, a random generator one word
    if (op === OP_CODE.NONE) worst.lists += run * (2 + length);
    if (op === OP_CODE.NEWI || op === OP_CODE.COPY) worst.lists += run * (2 + items.get(at)!);
    if (op === OP_CODE.RNG) worst.lists += run;
  });
  // a loop costs a unit for each turn after its first, each time it is entered
  for (const loop of fn.loops) worst.turns += times(loop.end, loop) * Math.max(0, loop.turns - 1);
  for (const call of fn.calls) {
    const run = times(call.at);
    const callee = of(call.callee);
    const base = (fn.code[call.at]! >>> 16) & 255;
    worst.instructions += run * callee.instructions;
    worst.turns += run * (1 + callee.turns);
    worst.lists += run * callee.lists;
    worst.depth = Math.max(worst.depth, 1 + callee.depth);
    worst.registers = Math.max(worst.registers, base + callee.registers);
  }
  return worst;
}
