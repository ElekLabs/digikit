import { describe, expect, it } from 'vitest';
import { check } from '../src/checker/checker.ts';
import { emit } from '../src/emitter/emitter.ts';
import { OPS } from '../src/gen/isa.ts';
import { parse } from '../src/parser.ts';
import { inGenerate } from './source.ts';

const compiled = (body: string, top = '') => emit(check(parse(inGenerate(body, top))));
const names = (body: string) => compiled(body).fns[0]!.code.map((w) => OPS[w >>> 24]!);

describe('Emitter', () => {
  it('uses the immediate form for a small number on either side', () => {
    expect(names('let x = ctx.pass; let y = 1 + x; let z = x - 3; let b = 5 > x;')).toEqual([
      'CTXPASS',
      'ADDI',
      'ADDI',
      'LTI',
      'NONE',
      'RET',
      'HALT',
    ]);
  });

  it('keeps one constant for a number used twice', () => {
    expect(compiled('let a = 100000; let b = 100000; let c = 200000;').consts).toEqual([100000, 200000]);
  });

  it('writes a branch that reads its own target into a temporary', () => {
    expect(names('let x = 1; x = x > 0 ? 2 : x;').slice(-4, -3)).toEqual(['MOV']);
    expect(names('let x = 1; let y = 1; x = y > 0 ? 2 : 3;')).not.toContain('MOV');
  });

  it('records the words and the turns of each loop', () => {
    const [fn] = compiled('for i in 0..3 { for j in 0..5 { } }').fns;
    expect(fn!.loops.map((l) => l.turns)).toEqual([5, 3]);
    const [inner, outer] = fn!.loops;
    expect(outer!.start).toBeLessThan(inner!.start);
    expect(outer!.end).toBeGreaterThan(inner!.end);
  });

  it('makes no jump backwards but the end of a loop', () => {
    const [fn] = compiled('if ctx.pass > 0 { } else { } for i in 0..2 { if i == 0 && ctx.pass > 1 { } }').fns;
    const back = fn!.code.filter((w) => w & 0x8000).map((w) => OPS[w >>> 24]!);
    expect(back).toEqual(['FORNEXT']);
  });
});
