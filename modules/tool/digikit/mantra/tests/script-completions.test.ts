import { describe, expect, it } from 'vitest';
import { completionsAt } from '../workbench/script-editor/completions';
import { helpAt } from '../workbench/script-editor/hover-help';

/** The labels offered at the `|` of `source`. */
function offered(source: string, asked = false) {
  const place = source.indexOf('|');
  return completionsAt(source.slice(0, place) + source.slice(place + 1), place, asked)?.options.map((o) => o.label);
}

const body = (typed: string) => `param keep 0..9 = 1;
fn helper(n: int) -> int { return n; }
fn generate(ctx: ctx) -> bools {
  let play = ctx.none();
  ${typed}
}`;

describe('completion', () => {
  it('offers choice after the name of a param, with its help on the word', () => {
    expect(offered('param map |')).toEqual(['choice']);
    const source = 'param map choice("A", "B") = "A";';
    expect(helpAt(source, source.indexOf('choice') + 1)?.title).toBe('choice("A", "B") = "A"');
  });

  it('offers the variables, params, functions, built-ins and words inside a function', () => {
    const labels = offered(body('p|'));
    expect(labels).toEqual(expect.arrayContaining(['play', 'ctx', 'keep', 'helper', 'min', 'ints', 'for', 'return']));
    expect(labels).not.toContain('generate');
    expect(labels).not.toContain('param');
    expect(labels).not.toContain('len');
  });

  it('offers only what belongs to the thing before the dot', () => {
    expect(offered(body('ctx.|'))).toEqual(['length', 'pass', 'track', 'previous', 'trigs', 'random', 'none']);
    expect(offered(body('let rng = ctx.random(1); rng.|'))).toEqual(['int']);
    expect(offered(body('play.|'))).toEqual(['len', 'copy']);
    expect(offered(body('keep.|'))).toEqual([]);
  });

  it('offers the types where a type is written and the item words outside a function', () => {
    expect(offered('fn f(a: b|')).toContain('bools');
    expect(offered('p|')).toEqual(['param', 'fn']);
  });

  it('offers nothing in a comment, in a number, for a new name or unasked on an empty line', () => {
    expect(offered(body('// ctx.|'))).toBeUndefined();
    expect(offered(body('let a = 1|'))).toBeUndefined();
    expect(offered(body('let pl|'))).toBeUndefined();
    expect(offered(body('for i in 0..|'))).toBeUndefined();
    expect(offered(body('|'))).toBeUndefined();
    expect(offered(body('|'), true)).toContain('play');
  });
});

describe('help on the name under the pointer', () => {
  const help = (source: string, word: string) => helpAt(source, source.indexOf(word) + 1)?.title;

  it('writes out a built-in with its arguments and result, a param and a variable', () => {
    const source = body('play[0] = ctx.random(keep).int(2) == 1;');
    expect(help(source, 'random')).toBe('ctx.random(int) -> rng');
    expect(help(source, 'int(2)')).toBe('rng.int(int) -> int');
    expect(help(source, 'keep).int')).toBe('param keep 0..9 = 1');
    expect(help(source, 'play[0]')).toBe('play: bools');
  });
});
