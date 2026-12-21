// The import-loop count of a service crate (tools/nx/layercheck/service-loops.mjs) on a small crate.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { checkServiceLoops, counts } from '../layercheck/service-loops.mjs';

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
