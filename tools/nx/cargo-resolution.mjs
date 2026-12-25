// Cargo's resolved graph of a workspace at a git ref or in the working tree, and whether it moved between two states. The test subset (test-subset.mjs)
// uses it to tell a Cargo.lock or Cargo.toml change that only adds crates from one that changes what an existing crate is built from: a new dependency
// entry can switch on a feature of an existing crate (feature unification), which no text diff of the manifest shows.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { toml } from './cargo-lock-slice.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const RUST_ENV = join(ROOT, 'tools', 'nx', 'rust-env.mjs');
// The built-in target that has the cfg of tools/patchkit/toolchain/m68k-cf-none-elf-a2.json (cargo metadata rejects a .json spec on stable).
const FIRMWARE_TRIPLE = 'm68k-unknown-none-elf';
const isTable = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

/** The stub files Cargo needs to load the package of a manifest text (auto-discovered and declared targets); [] for a virtual manifest. */
const stubsOf = (text) => {
  const m = toml(text);
  if (!isTable(m.package)) return [];
  const stubs = new Set(['src/lib.rs', 'src/main.rs']);
  if (m.lib?.path) stubs.add(m.lib.path);
  for (const kind of ['bin', 'example', 'test', 'bench']) {
    for (const t of m[kind] ?? []) {
      if (t.path) stubs.add(t.path);
      else if (kind === 'bin' && t.name) stubs.add(`src/bin/${t.name}.rs`);
      else if (t.name) stubs.add(`${kind === 'bin' ? 'src/bin' : `${kind}s`}/${t.name}.rs`);
    }
  }
  if (typeof m.package.build === 'string') stubs.add(m.package.build);
  else if (m.package.build !== false) stubs.add('build.rs');
  return [...stubs];
};

const walk = (dir, found = []) => {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) walk(join(dir, entry.name), found);
    else if (entry.name === 'Cargo.toml') found.push(join(dir, entry.name));
  }
  return found;
};

/** Writes every Cargo.toml and Cargo.lock (and the cargo and toolchain config) tracked at `ref` into `dir`, with stub targets. */
const materialise = (root, ref, dir) => {
  const archive = spawnSync(
    'git',
    [
      'archive',
      '--format=tar',
      ref,
      '--',
      ':(glob)**/Cargo.toml',
      ':(glob)**/Cargo.lock',
      '.cargo',
      'rust-toolchain',
      'rust-toolchain.toml',
    ],
    { cwd: root, maxBuffer: 1 << 28 },
  );
  // a pathspec that matches nothing (no .cargo) fails the archive: ask again for the manifests alone
  const tar =
    archive.status === 0
      ? archive
      : spawnSync('git', ['archive', '--format=tar', ref, '--', ':(glob)**/Cargo.toml', ':(glob)**/Cargo.lock'], {
          cwd: root,
          maxBuffer: 1 << 28,
        });
  if (tar.status !== 0) throw new Error('git archive failed');
  const untar = spawnSync('tar', ['-x', '-C', dir], { input: tar.stdout });
  if (untar.status !== 0) throw new Error('tar failed');
  for (const manifest of walk(dir)) {
    for (const stub of stubsOf(readFileSync(manifest, 'utf8'))) {
      const at = join(dirname(manifest), stub);
      if (existsSync(at)) continue;
      mkdirSync(dirname(at), { recursive: true });
      writeFileSync(at, '');
    }
  }
};

/** A path package is keyed by its manifest path relative to the repository root, so retargeting a path dependency moves the key. */
const keyOf = (pkg, root) =>
  `${pkg.name}@${pkg.version}+${pkg.source === null ? `path:${relative(root, pkg.manifest_path)}` : pkg.source.split('+')[0]}`;

/** The package of an edge key `pkgKey|kind|target`. */
const edgePackage = (edge) => edge.slice(0, edge.indexOf('|'));

/** The `Map<pkgKey, {features, deps}>` of `cargo metadata` output: features as resolved, dependencies as edges `pkgKey|kind|target` (kind `normal` or
 * `build`, target the cfg or triple of a target-specific dependency or empty) without the dev-only edges. */
export const resolutionOf = (meta, manifestDir) => {
  // the repository root as cargo spells it (it may not be the path we gave): the workspace root without the directory of the root manifest
  const ws = meta.workspace_root;
  const root = manifestDir === '.' ? ws : ws.slice(0, ws.length - manifestDir.length - 1);
  const keys = new Map(meta.packages.map((p) => [p.id, keyOf(p, root)]));
  const found = new Map();
  for (const node of meta.resolve.nodes) {
    const deps = node.deps.flatMap((d) =>
      d.dep_kinds
        .filter((k) => k.kind !== 'dev')
        .map((k) => `${keys.get(d.pkg)}|${k.kind ?? 'normal'}|${k.target ?? ''}`),
    );
    found.set(keys.get(node.id), {
      features: [...node.features].toSorted(),
      deps: [...new Set(deps)].toSorted(),
    });
  }
  return found;
};

/**
 * @param {string} root the repository root
 * @param {string | null} ref a git ref, or null for the working tree
 * @param {string} manifest the root manifest of the workspace, relative to root
 * @returns {Map<string, {features: string[], deps: string[]}> | null} Cargo's resolution (`--locked --offline`), or null when cargo cannot give it
 */
export const resolutionAt = (root, ref, manifest) => {
  let temp = null;
  try {
    let base = root;
    if (ref !== null) {
      const out = join(root, 'out');
      mkdirSync(out, { recursive: true });
      temp = mkdtempSync(join(out, 'cargo-resolution-'));
      materialise(root, ref, temp);
      base = temp;
    }
    const metadata = (extra) =>
      spawnSync(
        'node',
        [
          RUST_ENV,
          '--',
          'cargo',
          'metadata',
          '--format-version',
          '1',
          '--locked',
          '--offline',
          ...extra,
          '--manifest-path',
          join(base, manifest),
        ],
        { encoding: 'utf8', maxBuffer: 1 << 29 },
      );
    // The firmware builds for FIRMWARE_TRIPLE, so a feature that only another platform switches on does not move the image. When cargo refuses the
    // triple the union over all platforms is used. Accepted residual risk: the platform filter follows Cargo's own per-target feature resolution
    // and the built-in triple stands for the custom target spec (same arch, os, endianness and pointer width); a dependency that only the spec's
    // other cfg values would select is not seen.
    let done = metadata(['--filter-platform', FIRMWARE_TRIPLE]);
    if (done.status !== 0) done = metadata([]);
    if (done.status !== 0) return null;
    return resolutionOf(JSON.parse(done.stdout), dirname(manifest));
  } catch {
    return null;
  } finally {
    if (temp !== null) rmSync(temp, { recursive: true, force: true });
  }
};

const nameOf = (key) => key.slice(0, key.lastIndexOf('@'));
const same = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

/** True when the path package of `manifest` (relative to the repository root) gains a dependency on a package that was there already: no move of the
 * resolution, but the manifest still selects the tests of its crate. */
export const gainedEdge = (before, after, manifest) =>
  [...after].some(
    ([key, now]) =>
      key.endsWith(`+path:${manifest}`) &&
      now.deps.some((d) => !before.get(key)?.deps.includes(d) && before.has(edgePackage(d))),
  );

/**
 * @param {Map<string, {features: string[], deps: string[]}> | null} before
 * @param {Map<string, {features: string[], deps: string[]}> | null} after
 * @returns {boolean} true when a side is null, a package of one side has the same name but another version or source on the other (a bump), or a package
 * on both sides differs in features or loses a dependency on a package that is on both sides. A gained dependency does not count, and neither do
 * packages only on one side, whose name is not on the other: their code arrives through the sources that use it, and what they change in a shared
 * package shows as its features.
 */
export const resolutionMoved = (before, after) => {
  if (before === null || after === null) return true;
  const names = (map) => new Set([...map.keys()].map(nameOf));
  const beforeNames = names(before);
  const afterNames = names(after);
  for (const key of before.keys()) if (!after.has(key) && afterNames.has(nameOf(key))) return true;
  for (const key of after.keys()) if (!before.has(key) && beforeNames.has(nameOf(key))) return true;
  for (const [key, was] of before) {
    const now = after.get(key);
    if (!now) continue;
    if (!same(was.features, now.features)) return true;
    // a new edge (the gaining crate's manifest still counts: gainedEdge), or one to a package on one side only, changes code only through sources
    if (was.deps.some((d) => !now.deps.includes(d) && after.has(edgePackage(d)))) return true;
  }
  return false;
};
