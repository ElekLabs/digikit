import { describe, expect, it } from 'vitest';
import { compile } from '../src/index.ts';
import { errorOf, inGenerate } from './source.ts';

const compiles = (source: string) => expect(compile(source)).toMatchObject({ ok: true });

describe('Checker', () => {
  it.each([
    ['unknown-name', 'nope', inGenerate('let x = nope;')],
    ['unknown-name', 'nope', inGenerate('nope();')],
    ['unknown-name', 'ctx.tempo', inGenerate('let x = ctx.tempo;')],
    ['type', '1', inGenerate('if 1 { }')],
    ['type', 'true', inGenerate('let x = 1 + true;')],
    ['arguments', 'min(1)', inGenerate('let x = min(1);')],
    ['duplicate', 'let x = 2;', inGenerate('let x = 1; let x = 2;')],
    ['assign', 'i', inGenerate('for i in 0..4 { i = 0; }')],
    ['assign', 'n', inGenerate('n = 1;', 'param n 0..1 = 0;\n')],
    ['missing-return', 'generate', 'fn generate(ctx: ctx) -> bools { if true { return ctx.none(); } }'],
    ['entry', '', 'fn f() { }'],
    ['entry', 'generate', 'fn generate() -> bools { return ints(1); }'],
    ['type', '[]', inGenerate('let x = [];')],
    ['type', 'true', inGenerate('let x = [1, true];')],
    ['type', 'ctx.random(1)', inGenerate('let x = [ctx.random(1)];')],
  ])('reports %s at %j', (kind, at, source) => {
    expect(errorOf(source)).toEqual({ kind, at });
  });

  it('reads the context, the built-ins and the params', () => {
    compiles(
      inGenerate(
        'let n = ctx.length + ctx.pass + ctx.track; let a = abs(min(n, p) - max(1, 2)); let t = ctx.trigs[0] || ctx.previous[0];',
        'param p 0..3 = 1;\n',
      ),
    );
  });
});

describe('Checker list literals', () => {
  it('takes up to the longest list and no more', () => {
    const literal = (n: number) => inGenerate(`let x = [${Array(n).fill('true').join(',')}];`);
    compiles(literal(128));
    expect(errorOf(literal(129)).kind).toBe('limit');
  });

  it('types a literal by its elements', () => {
    compiles(inGenerate('let a: ints = [ctx.pass, 2]; let b: bools = [ctx.pass > 0, false];'));
  });
});

describe('ReadOnly', () => {
  const set = 'fn set(list: bools) { list[0] = true; }\n';
  const same = 'fn same(list: bools) -> bools { return list; }\n';

  it.each([
    ['ctx.previous itself', 'ctx.previous[0] = true;', '', 'ctx.previous[0]'],
    ['ctx.trigs itself', 'ctx.trigs[0] = true;', '', 'ctx.trigs[0]'],
    ['a variable', 'let p = ctx.previous; p[0] = true;', '', 'p[0]'],
    ['a variable given it later', 'let p = ctx.none(); p[0] = true; p = ctx.trigs;', '', 'p[0]'],
    ['variables of each other', 'let a = ctx.none(); let b = a; a = b; b[0] = true; a = ctx.previous;', '', 'b[0]'],
    ['either side of ?:', 'let p = ctx.pass > 0 ? ctx.none() : ctx.previous; p[0] = true;', '', 'p[0]'],
    ['a function that writes', 'set(ctx.previous);', set, 'ctx.previous'],
    ['two functions', 'outer(ctx.trigs);', `${set}fn outer(l: bools) { set(l); }\n`, 'ctx.trigs'],
    ['a function that returns it', 'let p = same(ctx.previous); p[0] = true;', same, 'p[0]'],
    ['a returned input', 'last(ctx)[0] = true;', 'fn last(c: ctx) -> bools { return c.previous; }\n', 'last(ctx)[0]'],
  ])('refuses a write through %s', (_, body, fns, at) => {
    expect(errorOf(inGenerate(body, fns))).toEqual({ kind: 'read-only', at });
  });

  it.each([
    ['a copy', 'let p = ctx.previous.copy(); p[0] = true;', ''],
    ['a copy given to a function that writes', 'set(ctx.trigs.copy());', set],
    ['a read through a function', 'read(ctx.previous);', 'fn read(l: bools) { let x = l[0]; }\n'],
    ['a new list from the same function', 'let p = same(ctx.none()); p[0] = true; let q = same(ctx.previous);', same],
  ])('allows %s', (_, body, fns) => {
    compiles(inGenerate(body, fns));
  });
});

describe('Checker params', () => {
  it.each([
    ['a reversed range', 'param a 4..1 = 2;', 'param'],
    ['a default outside the range', 'param a 1..4 = 5;', 'param'],
    ['a second param of a name', 'param a 0..1 = 0; param a 0..1 = 0;', 'duplicate'],
    ['a fifth param', 'param a 0..1=0; param b 0..1=0; param c 0..1=0; param d 0..1=0; param e 0..1=0;', 'limit'],
    ['a name longer than a generator parameter takes', `param ${'a'.repeat(19)} 0..1 = 0;`, 'limit'],
    ['one choice', 'param a choice("x") = "x";', 'limit'],
    ['17 choices', `param a choice(${Array.from({ length: 17 }, (_, i) => `"c${i}"`).join(', ')}) = "c0";`, 'limit'],
    ['an empty choice', 'param a choice("x", "") = "x";', 'limit'],
    ['a choice over 24 bytes', `param a choice("x", "${'é'.repeat(13)}") = "x";`, 'limit'],
    ['a choice twice', 'param a choice("x", "x") = "x";', 'param'],
    ['a default that is no choice', 'param a choice("x", "y") = "z";', 'param'],
    ['a bound that does not fit 16 bits', 'param a 0..40000 = 0;', 'limit'],
    ['a minimum above 1 below the length of the track', 'param a 2..length = 4;', 'param'],
  ])('refuses %s', (_, params, kind) => {
    expect(errorOf(inGenerate('', `${params}\n`)).kind).toBe(kind);
  });

  it('takes four params with names of the longest length', () => {
    compiles(inGenerate('', `param ${'a'.repeat(18)} 0..1=0; param b 0..1=0; param c 0..1=0; param d 0..1=0;\n`));
  });
});

describe('CallGraph', () => {
  it.each([
    ['itself', 'fn f() { f(); }', 'f()'],
    ['through another', 'fn f() { g(); }\nfn g() { f(); }', 'f()'],
  ])('refuses a function that calls %s', (_, fns, at) => {
    expect(errorOf(inGenerate('', `${fns}\n`))).toEqual({ kind: 'recursion', at });
  });
});

describe('Bounds', () => {
  it.each([
    '0..8',
    '0..ctx.length',
    '0..p',
    '2..p + 1',
    '0..on.len()',
    '0..min(ctx.pass, 16)',
    '0..ctx.pass % 8',
    '0..(ctx.length + 15) / 16',
    '0..r.int(5)',
    '0..(true ? 3 : p)',
    '0..abs(p - 9)',
  ])('knows the maximum of %s', (range) => {
    const body = `let on = ints(4); let r = ctx.random(1); for i in ${range} { }`;
    compiles(inGenerate(body, 'param p 0..8 = 1;\n'));
  });

  it.each([
    ['0..ctx.pass', 'ctx.pass'],
    ['ctx.pass * 2..4', ''],
    ['0..n', 'n'],
    ['0..on[0]', 'on[0]'],
  ])('refuses %s, which has no known maximum', (range, at) => {
    const body = `let on = ints(4); let n = 1; n = ctx.pass; for i in ${range} { }`;
    expect(errorOf(inGenerate(body))).toMatchObject({ kind: 'loop-bound', ...(at && { at }) });
  });

  it('gives an argument the range of everything the callers pass', () => {
    const f = 'fn f(n: int) { for i in 0..n { } }\n';
    compiles(inGenerate('f(3); f(ctx.length);', f));
    expect(errorOf(inGenerate('f(3); f(ctx.pass);', f)).kind).toBe('loop-bound');
  });

  it('follows an argument through two calls', () => {
    const fns = 'fn inner(m: int) { for i in 0..m { } }\nfn outer(n: int) { inner(n); }\n';
    compiles(inGenerate('outer(ctx.length);', fns));
  });
});
