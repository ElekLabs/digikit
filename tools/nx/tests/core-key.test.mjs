import { mkdirSync, mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, matchesGlob, sep } from 'node:path';
import { describe, expect, it } from 'vitest';
import { localResolution, main } from '../core-key.mjs';

const CRATES = ['packages/emulator/sharc-core-lib', 'packages/emulator/sharc-gen', 'packages/emulator/sharc-rt'];
const LOCK = 'version = 4\n[[package]]\nname = "sharc-rt"\nversion = "0.0.1"\n';

const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};

/** A tree with one file per kind of core input. */
const repo = () => {
  const root = mkdtempSync(join(tmpdir(), 'core-key-'));
  const files = {
    'Cargo.toml': '[workspace]',
    'Cargo.lock': LOCK,
    'packages/emulator/sharc-rt/src/lib.rs': 'fn rt() {}',
    'packages/emulator/sharc-gen/src/lib.rs': 'fn gen() {}',
    'packages/emulator/sharc-gen/build.rs': 'fn main() {}',
    'packages/emulator/sharc-core-lib/src/lib.rs': 'fn lib() {}',
    'packages/emulator/other/src/lib.rs': 'fn other() {}',
    'tools/devtools/core_store.py': 'recipe 1',
  };
  for (const [name, text] of Object.entries(files)) write(join(root, name), text);
  return root;
};

/** `cargo metadata` of the three core crates (the library links gen and rt); `external`: rt also depends on a registry crate. */
const metadata = (root, { external = false } = {}) => {
  const ids = CRATES.map((c) => `path+file://${join(root, c)}#0.0.1`);
  const registry = {
    id: 'registry+x#dep@1.0.0',
    source: 'registry+x',
    version: '1.0.0',
    manifest_path: '/cargo/dep/Cargo.toml',
  };
  const local = ids.map((id, i) => ({
    id,
    source: null,
    version: '0.0.1',
    manifest_path: join(root, CRATES[i], 'Cargo.toml'),
  }));
  const links = {
    [ids[0]]: ids.slice(1),
    [ids[1]]: [ids[2]],
    [ids[2]]: external ? [registry.id] : [],
    [registry.id]: [],
  };
  return {
    packages: [...local, registry],
    resolve: {
      root: ids[0],
      nodes: Object.entries(links).map(([id, dependencies]) => ({ id, dependencies, features: [] })),
    },
  };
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

const ask = (plan, meta) => JSON.parse(main(['key'], { read: () => JSON.stringify(plan), metadata: () => meta, list }));
const keyOf = (plan, meta) => ask(plan, meta).key;

describe('core library key', () => {
  it('follows every input of the library and nothing else', () => {
    const root = repo();
    const genDir = gen();
    const plan = planOf(root, genDir);
    const base = keyOf(plan, metadata(root));
    for (const name of [
      'Cargo.toml',
      'packages/emulator/sharc-gen/build.rs',
      'packages/emulator/sharc-rt/src/lib.rs',
    ]) {
      write(join(root, name), 'edited');
      expect(keyOf(plan, metadata(root)), name).not.toBe(base);
      write(
        join(root, name),
        name === 'Cargo.toml' ? '[workspace]' : name.endsWith('build.rs') ? 'fn main() {}' : 'fn rt() {}',
      );
    }
    write(join(root, 'packages/emulator/other/src/lib.rs'), 'changed'); // a crate the library does not link
    write(join(root, 'tools/devtools/core_store.py'), 'recipe 2'); // what the tooling decides is in the plan
    expect(keyOf(plan, metadata(root))).toBe(base);
    expect(keyOf({ ...plan, rustc: 'rustc 2' }, metadata(root))).not.toBe(base);
    write(join(genDir, 'new.rs'), '');
    expect(keyOf(plan, metadata(root))).not.toBe(base);
  });

  it('does not change with an unrelated lockfile change while the local resolution is proven', () => {
    const [main_, lane] = [repo(), repo()];
    const genDir = gen();
    write(join(lane, 'Cargo.lock'), `${LOCK}\n# another crate`);
    expect(keyOf(planOf(main_, genDir), metadata(main_))).toBe(keyOf(planOf(lane, genDir), metadata(lane)));
  });

  it.each([
    ['an external dependency', (root) => metadata(root, { external: true })],
    ['malformed metadata', () => undefined],
  ])('keeps the whole lockfile as an input for %s', (_, meta) => {
    const root = repo();
    const plan = planOf(root, gen());
    const base = ask(plan, meta(root));
    expect(base.legacy).toBeNull(); // keyed by Cargo.lock already
    write(join(root, 'Cargo.lock'), `${LOCK}# changed`);
    expect(keyOf(plan, meta(root))).not.toBe(base.key);
  });

  it('names the key an entry from before the lockfile projection has', () => {
    const root = repo();
    const answer = ask(planOf(root, gen()), metadata(root));
    expect(answer.legacy).toMatch(/^[0-9a-f]{64}$/);
    expect(answer.legacy).not.toBe(answer.key);
    expect(answer.flags['cargo-lock-closure']).toBeDefined();
  });

  it('follows the flags the build runs with, but not the target dir', () => {
    const root = repo();
    const genDir = gen();
    const key = (more) => keyOf(planOf(root, genDir, more), metadata(root));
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
    expect(keyOf(lane('a'), metadata(root))).toBe(keyOf(lane('b'), metadata(root)));
    expect(keyOf(lane('a'), metadata(root))).not.toBe(keyOf(planOf(root, genDir), metadata(root)));
    const dir = mkdtempSync(join(tmpdir(), 'core-prof-'));
    const profile = (name, text) => {
      write(join(dir, name), text);
      return planOf(root, genDir, {
        profdata: join(dir, name),
        env: { RUSTFLAGS: `-Cprofile-use=${join(dir, name)}` },
      });
    };
    const first = keyOf(profile('a.profdata', 'one'), metadata(root));
    expect(keyOf(profile('b.profdata', 'one'), metadata(root))).toBe(first);
    expect(keyOf(profile('a.profdata', 'two'), metadata(root))).not.toBe(first);
  });

  it('is an error, not a new key, when cargo cannot run', () => {
    const root = repo();
    expect(() =>
      main(['key'], {
        read: () => JSON.stringify(planOf(root, gen())),
        list,
        metadata: () => {
          throw new Error('cargo metadata failed');
        },
      }),
    ).toThrow('cargo metadata');
  });
});

describe('localResolution', () => {
  it('names the crates the library reaches, and gives up at any other crate', () => {
    const root = repo();
    expect(JSON.parse(localResolution(metadata(root), root))).toEqual({
      [CRATES[0]]: ['0.0.1', []],
      [CRATES[1]]: ['0.0.1', []],
      [CRATES[2]]: ['0.0.1', []],
    });
    expect(localResolution(metadata(root, { external: true }), root)).toBeNull();
  });
});
