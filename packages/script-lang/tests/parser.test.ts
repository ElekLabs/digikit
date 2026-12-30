import { describe, expect, it } from 'vitest';
import { parse } from '../src/parser.ts';
import { errorOf, inGenerate } from './source.ts';

describe('Parser', () => {
  it('gives each node its place in the source', () => {
    const source = 'fn f() { let x = 1 + 2; }';
    const [statement] = parse(source).fns[0]!.body;
    expect(statement).toMatchObject({ kind: 'let', name: 'x', init: { kind: 'bin', op: '+' } });
    expect(source.slice(statement!.start, statement!.end)).toBe('let x = 1 + 2;');
  });

  it.each([
    ['let x = 1 let y = 2;', 'syntax', 'let'],
    ['while true { }', 'syntax', 'while'],
    ['let x = "kick";', 'quoted-text', '"'],
    ["let x = 'kick';", 'quoted-text', "'"],
  ])('refuses %j where the fault is', (body, kind, at) => {
    expect(errorOf(inGenerate(body))).toEqual({ kind, at });
  });

  it('refuses a script that stops early at its end', () => {
    expect(errorOf('fn generate(ctx: ctx) -> bools {')).toEqual({ kind: 'syntax', at: '' });
  });

  it('counts lines and columns from 1', () => {
    expect(() => parse('fn f() {\n  ;\n}')).toThrow();
    expect(errorOf('fn f() {\n  ;\n}')).toEqual({ kind: 'syntax', at: ';' });
  });

  it('never shows the grammar expected tokens', () => {
    expect(() => parse('fn f() { let = 1; }')).toThrow(/^unexpected '='$/);
  });
});
