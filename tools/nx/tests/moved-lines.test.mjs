// The moved-lines check: a pure move passes strict, a changed line is listed, import and visibility noise is classified apart.
import { describe, expect, it } from 'vitest';
import { main } from '../moved-lines.mjs';

const diffOf = (files) =>
  files
    .map(
      ({ path, rm = [], add = [] }) =>
        `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n` +
        (rm.length ? `@@ -10,${rm.length} +9,0 @@\n${rm.map((l) => `-${l}`).join('\n')}\n` : '') +
        (add.length ? `@@ -9,0 +20,${add.length} @@\n${add.map((l) => `+${l}`).join('\n')}\n` : ''),
    )
    .join('');

const run = (files, args = ['--strict']) => main(args, () => diffOf(files));

describe('moved lines', () => {
  it('passes strict for a pure move across two files, ignoring indentation and blanks', () => {
    const body = ['fn a() {', '    1', '}', ''];
    const r = run([
      { path: 'src/big.rs', rm: body },
      { path: 'src/big/a.rs', add: ['fn a() {', '  1', '}'] },
    ]);
    expect(r.code).toBe(0);
    expect(r.out).toContain('matched as moved 3');
    expect(r.out).toContain('new 0, gone 0');
  });

  it('fails strict for a move plus one changed line and lists both sides', () => {
    const r = run([
      { path: 'src/big.rs', rm: ['fn a() {', '    1', '}'] },
      { path: 'src/big/a.rs', add: ['fn a() {', '    2', '}'] },
    ]);
    expect(r.code).toBe(1);
    expect(r.out).toContain('new 1, gone 1');
    expect(r.out).toMatch(/new \(1\)\n {2}src\/big\/a\.rs\n {4}21: 2/);
    expect(r.out).toMatch(/gone \(1\)\n {2}src\/big\.rs\n {4}11: 1/);
  });

  it('reports a report with exit 0 without --strict', () => {
    expect(run([{ path: 'a.rs', add: ['x'] }], []).code).toBe(0);
  });

  it('classifies import and visibility changes as noise, visibly', () => {
    const r = run([
      { path: 'src/big.rs', rm: ['use a::B;', 'fn f() {}', 'mod old;'] },
      { path: 'src/big/f.rs', add: ['use super::*;', 'pub(crate) fn f() {}', 'pub mod new;'] },
    ]);
    expect(r.code).toBe(0);
    expect(r.out).toContain('4 import/use/mod lines');
    expect(r.out).toContain('1 visibility-only');
    expect(r.out).toMatch(/visibility \(1\)\n {2}src\/big\/f\.rs\n {4}21: pub\(crate\) fn f\(\) \{\}/);
  });

  it('prints usage for --help and exits 2 for an unknown flag', () => {
    expect(
      main(['--help'], () => {
        throw new Error('ran git');
      }),
    ).toMatchObject({ code: 0 });
    expect(main(['--bogus']).code).toBe(2);
  });
});
