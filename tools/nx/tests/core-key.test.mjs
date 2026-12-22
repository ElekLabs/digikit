import { mkdirSync, mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, matchesGlob, sep } from 'node:path';
import { describe, expect, it } from 'vitest';
import { main } from '../core-key.mjs';

const CRATES = ['packages/emulator/sharc-core-lib', 'packages/emulator/sharc-gen', 'packages/emulator/sharc-rt'];
const NAMES = ['sharc-core-lib', 'sharc-gen', 'sharc-rt'];
const ROOT_TOML = (members, profile = 'opt-level = 3') =>
  `[workspace]\nmembers = [${members.map((m) => `"${m}"`).join(', ')}]\n[profile.release]\n${profile}\n`;
const manifest = (name) => `[package]\nname = "${name}"\nversion = "0.0.1"\n`;
const entry = (name, deps = [], version = '0.0.1') =>
  `[[package]]\nname = "${name}"\nversion = "${version}"\n${deps.length ? `dependencies = [${deps.map((d) => `"${d}"`).join(', ')}]\n` : ''}\n`;
/** The lock of the three core crates (the library links gen and rt, rt links `dep`), a crate `near` that rt does not reach and `outside`. */
const lock = ({ dep = '1.0.0', outside = '1.0.0' } = {}) =>
  `version = 4\n\n${entry('sharc-core-lib', ['sharc-gen', 'sharc-rt'])}${entry('sharc-gen', ['sharc-rt'])}${entry('sharc-rt', ['dep'])}${entry('dep', [], dep)}${entry('outside', ['dep'], outside)}`;

const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};

/** A tree with one file per kind of core input. */
const repo = () => {
  const root = mkdtempSync(join(tmpdir(), 'core-key-'));
  const files = {
    'Cargo.toml': ROOT_TOML([...CRATES, 'packages/emulator/other']),
    'Cargo.lock': lock(),
    'packages/emulator/sharc-rt/src/lib.rs': 'fn rt() {}',
    'packages/emulator/sharc-gen/src/lib.rs': 'fn gen() {}',
    'packages/emulator/sharc-gen/build.rs': 'fn main() {}',
    'packages/emulator/sharc-core-lib/src/lib.rs': 'fn lib() {}',
    'packages/emulator/other/src/lib.rs': 'fn other() {}',
    'packages/emulator/other/Cargo.toml': manifest('outside'),
    'tools/devtools/core_store.py': 'recipe 1',
  };
  CRATES.forEach((c, i) => {
    files[`${c}/Cargo.toml`] = manifest(NAMES[i]);
  });
  for (const [name, text] of Object.entries(files)) write(join(root, name), text);
  return root;
};

/** What git lists, without git: every file below the root that matches a glob. */
const list = (root, globs) =>
  readdirSync(root, { recursive: true })
    .map((n) => n.split(sep).join('/'))
    .filter((n) => globs.some((g) => matchesGlob(n, g)));

const gen = () => {
  const dir = mkdtempSync(join(tmpdir(), 'core-gen-'));
  write(join(dir, 'blocks_00.rs'), 'fn a() {}');
  return dir;
};

const planOf = (root, genDir, more = {}) => ({
  root,
  argv: ['cargo', 'build', '--target-dir', '/lane/t'],
  env: {},
  gen: genDir,
  profdata: null,
  instrument: null,
  triple: 't',
  rustc: 'rustc 1',
  ...more,
});

const keyOf = (plan) => JSON.parse(main(['key'], { read: () => JSON.stringify(plan), list })).key;

describe('core library key', () => {
  it('follows every input of the library and nothing else', () => {
    const root = repo();
    const genDir = gen();
    const plan = planOf(root, genDir);
    const base = keyOf(plan);
    for (const name of ['packages/emulator/sharc-gen/build.rs', 'packages/emulator/sharc-rt/src/lib.rs']) {
      write(join(root, name), 'edited');
      expect(keyOf(plan), name).not.toBe(base);
      write(join(root, name), name.endsWith('build.rs') ? 'fn main() {}' : 'fn rt() {}');
    }
    write(join(root, 'packages/emulator/other/src/lib.rs'), 'changed'); // a crate the library does not link
    write(join(root, 'tools/devtools/core_store.py'), 'recipe 2'); // what the tooling decides is in the plan
    expect(keyOf(plan)).toBe(base);
    expect(keyOf({ ...plan, rustc: 'rustc 2' })).not.toBe(base);
    write(join(genDir, 'new.rs'), '');
    expect(keyOf(plan)).not.toBe(base);
  });

  it('leaves the key alone for a new workspace member and for a lock entry outside the closure', () => {
    const [base, lane] = [repo(), repo()];
    const genDir = gen();
    write(join(lane, 'Cargo.toml'), ROOT_TOML([...CRATES, 'packages/emulator/other', 'services/new']));
    write(join(lane, 'services/new/Cargo.toml'), manifest('new'));
    write(join(lane, 'Cargo.lock'), `${lock({ outside: '2.0.0' })}${entry('new', ['dep'])}`);
    expect(keyOf(planOf(lane, genDir))).toBe(keyOf(planOf(base, genDir)));
  });

  it('follows the profile and the lock entries of the closure', () => {
    const root = repo();
    const plan = planOf(root, gen());
    const base = keyOf(plan);
    write(join(root, 'Cargo.toml'), ROOT_TOML([...CRATES, 'packages/emulator/other'], 'opt-level = 2'));
    expect(keyOf(plan), 'profile.release').not.toBe(base);
    write(join(root, 'Cargo.toml'), ROOT_TOML([...CRATES, 'packages/emulator/other']));
    expect(keyOf(plan)).toBe(base);
    write(join(root, 'Cargo.lock'), lock({ dep: '1.0.1' })); // a crate rt links
    expect(keyOf(plan), 'lock entry in the closure').not.toBe(base);
  });

  it('follows the flags the build runs with, but not the target dir', () => {
    const root = repo();
    const genDir = gen();
    const key = (more) => keyOf(planOf(root, genDir, more));
    const base = key({});
    expect(key({ env: { RUSTFLAGS: '-Ctarget-cpu=native' } })).not.toBe(base);
    expect(key({ env: { CARGO_PROFILE_RELEASE_LTO: 'fat' } })).not.toBe(base);
    expect(key({ env: { UNRELATED: '1' } })).toBe(base);
    expect(key({ argv: ['cargo', 'build', '--features', 'x', '--target-dir', '/lane/t'] })).not.toBe(base);
    expect(key({ argv: ['cargo', 'build', '--target-dir', '/elsewhere'] })).toBe(base);
  });

  it('is the same in every lane for an instrumented library, and for a profile moved to another path', () => {
    const root = repo();
    const genDir = gen();
    const lane = (name) => planOf(root, genDir, {
      instrument: `/${name}/raw`,
      env: { RUSTFLAGS: `-Cprofile-generate=/${name}/raw` },
    }); // prettier-ignore
    expect(keyOf(lane('a'))).toBe(keyOf(lane('b')));
    expect(keyOf(lane('a'))).not.toBe(keyOf(planOf(root, genDir)));
    const dir = mkdtempSync(join(tmpdir(), 'core-prof-'));
    const profile = (name, text) => {
      write(join(dir, name), text);
      return planOf(root, genDir, {
        profdata: join(dir, name),
        env: { RUSTFLAGS: `-Cprofile-use=${join(dir, name)}` },
      });
    };
    const first = keyOf(profile('a.profdata', 'one'));
    expect(keyOf(profile('b.profdata', 'one'))).toBe(first);
    expect(keyOf(profile('a.profdata', 'two'))).not.toBe(first);
  });
});
