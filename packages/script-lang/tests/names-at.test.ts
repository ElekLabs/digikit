import { describe, expect, it } from 'vitest';
import { namesAt } from '../src/names/names-at.ts';

/** The names at the `|` of `source`. */
function at(source: string) {
  const place = source.indexOf('|');
  return namesAt(source.slice(0, place) + source.slice(place + 1), place);
}

const names = (source: string) => Object.fromEntries(at(source).variables.map((v) => [v.name, v.type]));

describe('the names at a place of a script that does not compile', () => {
  it('has the arguments and the variables in scope with their types, not those of a closed block', () => {
    const source = `fn generate(ctx: ctx) -> bools {
      let play = ctx.none();
      if true { let gone = 1; }
      for s in 0..16 {
        let rng = ctx.random(s);
        pl|
      }
    }`;
    expect(names(source)).toEqual({ ctx: 'ctx', play: 'bools', s: 'int', rng: 'rng' });
  });

  it('keeps the params and the other functions when the text around the place is broken', () => {
    const found = at(`param keep 0..100 = 75;
      fn generate(ctx: ctx) -> bools { let x = nothing; let y = (; x| }
      fn broken( { }
      fn later(a: int) -> int { let = ; }`);
    expect(found.params.map((p) => p.name)).toEqual(['keep']);
    expect(found.functions.map((f) => f.name)).toEqual(['generate', 'later']);
    expect(found.variables.map((v) => v.name)).toEqual(['ctx', 'x']);
  });

  it('stays in the function when a broken statement is far above the place', () => {
    const found = at(`fn generate(ctx: ctx) -> bools {
      let a = ctx.none();
      let b = (;
      if a[0] ( { let c = 1; }
      let d = 1;
      let e = 2;
      let f = 3;
      let g = 4;
      let h = 5;
      let i = 6
      let j = 7;
      a.|
    }`);
    expect(found.inBody).toBe(true);
    expect(found.beforeDot).toBe('bools');
    expect(found.variables.map((v) => v.name)).toEqual(['ctx', 'a', 'd', 'e', 'f', 'g', 'h', 'j']);
  });

  it.each([
    ['ctx.|', 'ctx'],
    ['ctx.previous.co|', 'bools'],
    ['ctx.random(ctx.pass % 4).|', 'rng'],
    ['let a = ints(4); a.|', 'ints'],
    ['unknown.|', null],
    ['ctx|', undefined],
  ])('gives the type before the dot of %s', (typed, type) => {
    expect(at(`fn generate(ctx: ctx) -> bools { ${typed} }`).beforeDot).toBe(type);
  });

  it('knows that a place outside the braces is in no function', () => {
    expect(at('param a 0..1 = 0; |').inBody).toBe(false);
    expect(at('fn generate(ctx: ctx) -> bools { } |').inBody).toBe(false);
  });
});
