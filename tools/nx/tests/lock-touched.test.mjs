import { describe, expect, it } from 'vitest';
import { touchedCrates } from '../lock-touched.mjs';

const lock = (wry) =>
  `version = 4\n[[package]]\nname = "app"\nversion = "0.1.0"\ndependencies = ["wry"]\n[[package]]\nname = "tool"\nversion = "0.1.0"\n` +
  `[[package]]\nname = "wry"\nversion = "${wry}"\nsource = "registry+x"\nchecksum = "c${wry}"\n`;
const files = (wry, profile = '3') => ({
  'Cargo.lock': lock(wry),
  'Cargo.toml': `[workspace]\nmembers = ["app", "tool"]\n[profile.release]\nopt-level = ${profile}\n`,
  'app/Cargo.toml': '[package]\nname = "app"\n',
  'tool/Cargo.toml': '[package]\nname = "tool"\n',
});
const touched = (a, b) => touchedCrates({ before: (f) => a[f], after: (f) => b[f] }, ['app', 'tool']);

describe('the crates a lock or root manifest change touches', () => {
  it('names the crates whose closure holds the bumped crate', () => {
    expect(touched(files('1.0.0'), files('1.0.1'))).toEqual(['app/Cargo.toml']);
  });

  it('names every crate for a profile edit', () => {
    expect(touched(files('1.0.0'), files('1.0.0', '2'))).toEqual(['app/Cargo.toml', 'tool/Cargo.toml']);
  });

  it('names no crate for an unchanged lock', () => {
    expect(touched(files('1.0.0'), files('1.0.0'))).toEqual([]);
  });
});
