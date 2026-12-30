/**
 * The most that a run can use on a track of `length` steps. It is an upper bound.
 * Each word counts once for each turn of its loops. A call adds the called function.
 * Both sides of an `if` count. It reads the emitted words and the checker's maxima.
 * Scripts have no recursion, so calls form no cycle.
 */
import type { Compiled, CompiledFn } from './emitter/compiled.ts';
import { OP_CODE } from './gen/isa.ts';

export interface WorstCase {
  instructions: number;
  /** loop turns and calls, which the run budget counts */
  turns: number;
  /** the depth of nested calls */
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
  /** how often the word at `at` runs, or how often the loop `skip` is entered */
  const times = (at: number, skip?: CompiledFn['loops'][number]) =>
    fn.loops.reduce((n, loop) => (loop !== skip && at >= loop.start && at <= loop.end ? n * loop.turns : n), 1);
  const items = new Map(fn.lists.map((list) => [list.at, list.items]));
  const worst: WorstCase = { instructions: 0, turns: 0, depth: 0, registers: fn.nregs, lists: 0 };

  fn.code.forEach((word, at) => {
    const run = times(at);
    worst.instructions += run;
    const op = word >>> 24;
    // a list takes its items and two header words; a random generator takes one
    if (op === OP_CODE.NONE) worst.lists += run * (2 + length);
    if (op === OP_CODE.NEWI || op === OP_CODE.COPY) worst.lists += run * (2 + items.get(at)!);
    if (op === OP_CODE.RNG) worst.lists += run;
    // HIGHEST makes a list as long as its input and costs one budget unit per item
    if (op === OP_CODE.HIGHEST) {
      worst.lists += run * (2 + items.get(at)!);
      worst.turns += run * items.get(at)!;
      worst.instructions += run * items.get(at)!;
    }
  });
  // each entry of a loop costs one unit per turn after the first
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
