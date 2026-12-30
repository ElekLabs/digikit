import { describe, expect, it } from 'vitest';
import { compile, type CompileResult } from '../src/index.ts';
import { chain, inGenerate, lets } from './source.ts';

const warnings = (source: string, costBudget?: number) => {
  const result = compile(source, { costBudget }) as Extract<CompileResult, { ok: true }>;
  expect(result.ok).toBe(true);
  return result.diagnostics.map((d) => [d.severity, d.kind, d.message]);
};

describe('compile: the limits of a run', () => {
  it('refuses calls deeper than a run allows', () => {
    expect(warnings(chain(32))).toEqual([]);
    expect(compile(chain(33))).toMatchObject({
      ok: false,
      diagnostics: [{ kind: 'limit', message: 'calls go 33 deep; a run allows 32' }],
    });
  });

  it('refuses functions that together need more registers than a run has', () => {
    const fns = [0, 1, 2, 3, 4].map((i) => `fn f${i}() { ${lets(110)} f${i + 1}(); }\n`).join('');
    const { diagnostics } = compile(inGenerate('f0();', `${fns}fn f5() { }\n`));
    expect(diagnostics.map((d) => d.kind)).toEqual(['limit']);
    expect(diagnostics[0]!.message).toMatch(/need \d+ registers; a run has 512/);
  });

  it('takes brackets 20 deep and refuses a script too deep to read', () => {
    const nested = (depth: number) => compile(inGenerate(`let x = ${'('.repeat(depth)}1${')'.repeat(depth)};`));
    expect(nested(20).ok).toBe(true);
    expect(nested(20000)).toMatchObject({ ok: false, diagnostics: [{ kind: 'limit' }] });
  });

  it('warns of too many loop turns from the track length on which they can happen', () => {
    const body = 'for a in 0..ctx.length { for b in 0..ctx.length { for c in 0..2 { } } }';
    expect(warnings(inGenerate(body))).toEqual([
      [
        'warning',
        'turns',
        'on a track of 101 steps or more, a run can take more than 20000 loop turns and calls (up to 32767 at 128 steps): it then stops with no result, and the pass in force stays',
      ],
    ]);
  });

  it('warns of too much list memory', () => {
    expect(warnings(inGenerate('for i in 0..16 { let list = ints(128); }'))).toEqual([
      [
        'warning',
        'memory',
        'on a track of any length, a run can need more than 1024 words of lists (up to 2470 at 128 steps): it then stops with no result, and the pass in force stays',
      ],
    ]);
  });

  it('warns over the instruction budget the caller passes', () => {
    const source = inGenerate('for i in 0..128 { }');
    const { cost } = compile(source) as Extract<CompileResult, { ok: true }>;
    expect(warnings(source, cost)).toEqual([]);
    expect(warnings(source, cost - 1)).toEqual([['warning', 'cost', expect.any(String)]]);
  });
});

describe('compile: the result', () => {
  it('has the params of the script, in the order that a run takes their values', () => {
    const result = compile(inGenerate('', 'param keep 0..100 = 75;\nparam extra 0..8 = 2;\n'));
    expect(result).toMatchObject({
      ok: true,
      params: [
        { name: 'keep', min: 0, max: 100, def: 75 },
        { name: 'extra', min: 0, max: 8, def: 2 },
      ],
    });
  });
});
