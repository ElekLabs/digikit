import { describe, expect, it } from 'vitest';
import type { Compiled, CompiledFn } from '../src/emitter/compiled.ts';
import { OP_CODE } from '../src/gen/isa.ts';
import { worstCase } from '../src/worst-case.ts';

const fn = (words: number, parts: Partial<CompiledFn> = {}): CompiledFn => ({
  nparams: 0,
  nregs: 1,
  code: Array<number>(words).fill(0),
  loops: [],
  calls: [],
  lists: [],
  ...parts,
});
const program = (...fns: CompiledFn[]): Compiled => ({ description: '', params: [], consts: [], fns, entry: 0 });

describe('worstCase', () => {
  it('counts a word once for each turn of the loops around it', () => {
    const loops = [
      { start: 2, end: 3, turns: 10 },
      { start: 1, end: 4, turns: 3 },
    ];
    // words 0 and 5 once, 1 and 4 three times, 2 and 3 thirty times
    expect(worstCase(program(fn(6, { loops })), 1).instructions).toBe(2 + 2 * 3 + 2 * 30);
  });

  it('counts a unit and the words of its list for each item a highest looks through', () => {
    const code = [OP_CODE.HIGHEST << 24];
    const highest = fn(1, { code, lists: [{ at: 0, items: 16 }], loops: [{ start: 0, end: 0, turns: 3 }] });
    // the loop's two later turns, and 16 for each of the three runs
    expect(worstCase(program(highest), 16)).toMatchObject({ turns: 2 + 3 * 16, lists: 3 * 18 + 2 * 18 });
  });

  it('adds the cost of a call for each turn of the loop around it', () => {
    const entry = fn(3, { loops: [{ start: 1, end: 1, turns: 4 }], calls: [{ at: 1, callee: 1 }] });
    expect(worstCase(program(entry, fn(7)), 1).instructions).toBe(1 + 4 + 1 + 4 * 7);
  });

  it('costs a unit for each call and each turn of a loop after its first', () => {
    const loops = [
      { start: 2, end: 3, turns: 10 },
      { start: 1, end: 4, turns: 3 },
    ];
    // the outer loop goes back twice; the inner one is entered three times and goes back nine times each
    expect(worstCase(program(fn(6, { loops })), 1).turns).toBe(2 + 3 * 9);
    const calls = [{ at: 2, callee: 1 }];
    const callee = fn(2, { loops: [{ start: 0, end: 1, turns: 5 }] });
    expect(worstCase(program(fn(4, { loops: [{ start: 1, end: 3, turns: 2 }], calls }), callee), 1).turns).toBe(
      1 + 2 * 5,
    );
  });

  it('adds the registers of the called functions to the base of each call, and takes the deepest chain', () => {
    const call = (at: number, callee: number, base: number) => ({
      code: (i: number) => (i === at ? (base << 16) >>> 0 : 0),
      calls: [{ at, callee }],
    });
    const one = call(0, 1, 3);
    const two = call(0, 2, 4);
    const entry = fn(1, { nregs: 5, code: [one.code(0)], calls: one.calls });
    const middle = fn(1, { nregs: 6, code: [two.code(0)], calls: two.calls });
    expect(worstCase(program(entry, middle, fn(1, { nregs: 9 })), 1)).toMatchObject({ depth: 2, registers: 3 + 4 + 9 });
  });

  it('counts the input lists and each list the run makes, at the length it is asked for', () => {
    const code = [OP_CODE.NONE, OP_CODE.NEWI, OP_CODE.COPY, OP_CODE.RNG].map((op) => (op << 24) >>> 0);
    const lists = [
      { at: 1, items: 10 },
      { at: 2, items: 20 },
    ];
    const loops = [{ start: 0, end: 0, turns: 3 }];
    // two inputs, three NONE, the two lists and the generator
    expect(worstCase(program(fn(4, { code, lists, loops })), 16).lists).toBe(2 * 18 + 3 * 18 + 12 + 22 + 1);
  });
});
