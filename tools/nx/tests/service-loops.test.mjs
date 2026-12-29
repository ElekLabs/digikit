// The import-loop count of a service crate (tools/nx/layercheck/service-loops.mjs) on a small crate.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { checkServiceLoops, counts, scan } from '../layercheck/service-loops.mjs';

const dirs = [];
afterEach(() => {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

/** A repository root with `services/demo/src` made of `files` (path under src -> text) and the baseline. */
const repo = (files, baseline = {}) => {
  const root = mkdtempSync(join(tmpdir(), 'loops-'));
  dirs.push(root);
  for (const [rel, text] of Object.entries(files)) {
    const path = join(root, 'services/demo/src', rel);
    mkdirSync(join(path, '..'), { recursive: true });
    writeFileSync(path, text);
  }
  mkdirSync(join(root, 'config'));
  writeFileSync(join(root, 'config/service-loops-baseline.json'), JSON.stringify(baseline));
  return root;
};

describe('service import loops', () => {
  it('counts the modules of a cycle, through crate:: and super::, and leaves tests out', () => {
    const root = repo({
      'lib.rs': 'pub mod a; pub mod b; pub mod c; pub mod d;',
      'a.rs': 'use crate::b::X;',
      'b.rs': 'use super::a::Y;',
      'c/mod.rs': 'use crate::d::Z;',
      'c/tests.rs': 'use crate::a::T;',
      'd.rs': 'pub struct Z;',
    });
    expect(counts(root)).toEqual({ demo: { looped: 2, of: 4 } });
  });

  it('reaches another top-level module from a nested file only by crate:: or super::super::', () => {
    const root = repo({
      'lib.rs': '',
      'a/f.rs': 'use super::g::G; use crate::b::B;',
      'a/g.rs': '',
      'b.rs': 'use super::a::A;',
    });
    expect(counts(root).demo.looped).toBe(2);
  });

  it('refuses a count above the baseline and a count below it that the baseline does not say', () => {
    const files = { 'lib.rs': '', 'a.rs': 'use crate::b::X;', 'b.rs': 'use crate::a::Y;' };
    expect(checkServiceLoops(repo(files, { demo: { looped: 2, of: 2 } }))).toEqual([]);
    expect(checkServiceLoops(repo(files, {}))[0].message).toMatch(/baseline allows 0/);
    expect(checkServiceLoops(repo(files, { demo: { looped: 5, of: 2 } }))[0].instead).toMatch(/lower the entry/);
  });
});

describe('service import loops: the forms of a use', () => {
  const loops = (a) => counts(repo({ 'lib.rs': '', 'a.rs': a, 'b.rs': 'use crate::a::X;', 'c.rs': '' })).demo.looped;

  it.each([
    ['a plain path', 'use crate::b::X;'],
    ['a group', 'use crate::{c, b};'],
    ['a nested group', 'use crate::{c, x::{y}, b::{Z, self}};'],
    ['a group of super', 'use super::{c, b};'],
    ['a rename', 'use crate::b as other;'],
    ['a renamed member of a group', 'use crate::{c, b::Q as R};'],
    ['a pub(crate) use', 'pub(crate) use crate::b::X;'],
    ['a use across lines', 'use crate::{\n    c,\n    b,\n};'],
    ['an inline path', 'fn f() { crate::b::go(); }'],
    ['a super::super path from a group', 'use super::super::b::X;'],
  ])('sees %s', (name, text) => {
    // `super::super::b` from a file at the top level is not a path of the crate: the others must make the loop
    expect(loops(text)).toBe(name.includes('super::super') ? 0 : 2);
  });

  it.each([
    ['self', 'use self::{c, b};'],
    ['a comment', '// use crate::b::X;\n/* use crate::b::X; */'],
    ['a string', 'const S: &str = "use crate::b::X;";'],
    ['a test module', '#[cfg(test)]\nmod tests {\n    use super::super::b;\n    use crate::b::X;\n}'],
    ['a glob and a self-only group', 'use crate::*;\nuse crate::{self};'],
    ['a module name that is not top-level', 'use crate::zz::{b};'],
  ])('does not see %s', (_, text) => {
    expect(loops(text)).toBe(0);
  });

  it('sees a super:: from the mod.rs of a folder module as the crate root', () => {
    const root = repo({ 'lib.rs': '', 'a/mod.rs': 'use super::{b};', 'a/g.rs': '', 'b.rs': 'use crate::a::X;' });
    expect(counts(root).demo.looped).toBe(2);
  });
});

describe('service import loops: what the reader must not be fooled by', () => {
  const loops = (files) => counts(repo({ 'lib.rs': '', 'b.rs': 'use crate::a::X;', 'c.rs': '', ...files })).demo.looped;

  it('follows a #[path] module as a child of the module that declares it', () => {
    expect(loops({ 'a.rs': '#[path = "shared/g.rs"]\nmod g;', 'shared/g.rs': 'use crate::b::B;' })).toBe(2);
    // a file that is loaded by #[path] from the module root of a folder: the path is relative to the declaring file's folder
    expect(
      loops({ 'a/mod.rs': '#[cfg(unix)]\n#[path = "../shared/g.rs"]\nmod g;', 'shared/g.rs': 'use crate::b::B;' }),
    ).toBe(2);
  });

  it('does not run in a circle through a #[path] file that loads itself', () => {
    expect(loops({ 'a.rs': '#[path = "a.rs"] mod again;' })).toBe(0);
  });

  it('reads a module that lib.rs loads by #[path] under the name it is declared with', () => {
    const root = repo({
      'lib.rs': '#[path = "other.rs"]\nmod a;',
      'other.rs': 'use crate::b::B;',
      'b.rs': 'use crate::a::A;',
    });
    expect(counts(root).demo).toEqual({ looped: 2, of: 2 });
  });

  it('reads super:: inside an inline mod as the file module, one level up for each level of nesting', () => {
    // in a.rs `mod inner { use super::super::b::X; }`: inner -> a -> crate root, so it reaches b
    expect(loops({ 'a.rs': 'mod inner { use super::super::b::X; }' })).toBe(2);
    // `super::b` there is `a::b`, a name inside a: no edge
    expect(loops({ 'a.rs': 'mod inner { use super::b::X; }' })).toBe(0);
    expect(loops({ 'a.rs': 'mod inner { mod deeper { fn f() { super::super::super::b::go(); } } }' })).toBe(2);
    // the block after the inline mod is the file's module again
    expect(loops({ 'a.rs': 'mod inner { fn f() {} }\nuse super::b::X;' })).toBe(2);
  });

  it('does not take the quote of a char literal for the start of a string', () => {
    expect(loops({ 'a.rs': 'fn q(c: char) -> bool { c == \'"\' }\nuse crate::b::X;\nconst S: &str = "x";' })).toBe(2);
    expect(loops({ 'a.rs': "fn q() -> char { '\\'' }\nuse crate::b::X;\nconst S: &str = \"'\";" })).toBe(2);
    // and a lifetime is not a char literal: the quote does not swallow the code up to the next quote
    expect(loops({ 'a.rs': "fn f<'a>(x: &'a str) -> &'a str { x }\nuse crate::b::X;" })).toBe(2);
  });

  it('does not read a path in a raw string, and reads the code after it', () => {
    expect(loops({ 'a.rs': 'const S: &str = r#"use crate::b::X; " still inside"#;' })).toBe(0);
    expect(loops({ 'a.rs': 'const S: &str = r"use crate::b::X;";\nconst T: &[u8] = br##"crate::b::go()"##;' })).toBe(0);
    expect(loops({ 'a.rs': 'const S: &str = r#"x " y"#;\nuse crate::b::X;\nconst T: &str = "z";' })).toBe(2);
  });

  it('leaves out the file that #[cfg(test)] mod x; loads, wherever it lies', () => {
    expect(loops({ 'a.rs': '#[cfg(test)]\nmod helper;', 'a/helper.rs': 'use crate::b::X;' })).toBe(0);
    expect(
      loops({
        'a.rs': '#[cfg(test)] mod helper;',
        'a/helper/mod.rs': 'use crate::b::X;',
        'a/helper/more.rs': 'use crate::b::X;',
      }),
    ).toBe(0);
    expect(
      loops({
        'a/mod.rs': '#[cfg(test)]\n#[allow(dead_code)]\npub(crate) mod helper;',
        'a/helper.rs': 'use crate::b::X;',
      }),
    ).toBe(0);
    expect(
      loops({ 'a.rs': '#[cfg(test)] #[path = "../fixtures/f.rs"] mod f;', 'fixtures/f.rs': 'use crate::b::X;' }),
    ).toBe(0);
    // not a test: the same file declared without the attribute
    expect(loops({ 'a.rs': 'mod helper;', 'a/helper.rs': 'use crate::b::X;' })).toBe(2);
    // a module that lib.rs declares for tests is not one of the service's modules
    const root = repo({
      'lib.rs': '#[cfg(test)]\nmod fixtures;',
      'fixtures.rs': 'use crate::b::X;',
      'b.rs': 'use crate::fixtures::F;',
    });
    expect(counts(root).demo).toEqual({ looped: 0, of: 1 });
  });

  it('leaves out an inline test module that has another attribute beside cfg(test)', () => {
    expect(loops({ 'a.rs': '#[cfg(test)]\n#[allow(unused)]\nmod t { use crate::b::X; }' })).toBe(0);
    expect(loops({ 'a.rs': '#[cfg(not(test))]\nmod t { use crate::b::X; }' })).toBe(2);
  });

  it.each([
    ['a call', 'fn f() { crate::b::go(); }'],
    ['a type', 'struct S(crate::b::T);'],
    ['a generic argument', 'fn f(_: Vec<crate::b::T>) {}'],
    ['a qualified path', 'fn f() { <crate::b::T as Tr>::go(); }'],
    ['an as', 'fn f(x: u8) { let _ = x as crate::b::W; }'],
    ['a line break after ::', 'fn f() { crate::\n        b::go(); }'],
    ['a super path', 'mod m { fn f() { super::super::b::go(); } }'],
    ['an expression in a macro call', 'fn f() { println!("{}", crate::b::K); }'],
  ])('sees a path with no use: %s', (_, text) => {
    expect(loops({ 'a.rs': text })).toBe(2);
  });

  it('does not take pub(crate) or a bare crate for a path', () => {
    expect(loops({ 'a.rs': 'pub(crate) fn f() {}\nfn g() -> usize { let crate_b = 1; crate_b }' })).toBe(0);
  });

  it('scan blanks comments with nesting, and keeps the text of a string for #[path]', () => {
    const { code, strings } = scan('/* a /* b */ still comment */ x // y\n#[path = "q/r.rs"] mod m;');
    expect(code).not.toMatch(/comment|y/);
    expect(code).toMatch(/#\[path = "0"\] mod m;/);
    expect(strings).toEqual(['q/r.rs']);
  });
});
