// The part of Cargo.lock and of the root Cargo.toml that one Cargo package can see: a hash of the lock entries of its dependency closure and of the root
// manifest fields that reach it. A lock or manifest change that touches no crate of the closure leaves the hash alone, so it selects no task of the
// package (docs/TESTING.md "Nx cache").
//
//   node tools/nx/cargo-lock-slice.mjs PACKAGE...      prints the hash of the union of the closures (a Nx `runtime` input; run from the workspace root)
//
// The closure is read from Cargo.lock itself: its `dependencies` lists every normal, build and dev dependency of a package on every platform, so the
// closure is a superset of what any one build links, never smaller. The workspace crates in the closure are read from their manifests for the fields they
// inherit from the root (`x.workspace = true`, `[lints] workspace = true`); `[profile]`, `[patch]`, `[replace]` and the `[workspace]` keys other than the member list and the inherited tables stay in every slice, as cargo applies them
// to every build. Anything this reader does not understand (a lock entry it cannot parse, a manifest it cannot read, an unknown package) gives the hash
// of the whole of Cargo.lock and Cargo.toml: wider, never narrower.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { workspaceMembers } from './cargo-members.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
/** A parsed TOML text; the lock and the manifests are read field by field, so they are untyped here. */
const toml = (text) => /** @type {any} */ (parse(text));
const sha = (text) => createHash('sha256').update(text).digest('hex');

/** Stable text of a parsed TOML value: object keys sorted. */
export const canonical = (value) =>
  JSON.stringify(value, (_, v) =>
    v && typeof v === 'object' && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).toSorted(([a], [b]) => (a < b ? -1 : 1)))
      : v,
  );

/** The lock entries (`[[package]]`) a dependency string `name`, `name version` or `name version (source)` can mean. */
const candidates = (byName, text) => {
  const [name, version] = text.split(' ');
  const all = byName.get(name) ?? [];
  const found = version === undefined ? all : all.filter((p) => p.version === version);
  if (!found.length) throw new Error(`Cargo.lock lists the dependency ${text}, which has no entry`);
  return found;
};

/** Every `workspace = true` name a manifest inherits: dependency names (by table) and whether it takes the package fields or the lints. */
const inherited = (manifest) => {
  const deps = new Set();
  let packageFields = false;
  const tables = [manifest, ...Object.values(manifest.target ?? {})];
  for (const table of tables)
    for (const kind of ['dependencies', 'dev-dependencies', 'build-dependencies'])
      for (const [name, spec] of Object.entries(table[kind] ?? {})) if (spec?.workspace === true) deps.add(name);
  for (const value of Object.values(manifest.package ?? {})) if (value?.workspace === true) packageFields = true;
  return { deps, packageFields, lints: manifest.lints?.workspace === true };
};

/**
 * The hash of the slice of the given packages.
 * @param {{ lock: string, root: string, members: Record<string, string> }} files the text of Cargo.lock and of the root Cargo.toml, and the text of the
 *   manifest of each workspace member by folder
 * @param {string[]} packages the Cargo package names to start from
 * @returns {string} sha256 hex; `whole:` + sha256 of the two files when the slice cannot be decided
 */
export const sliceOf = ({ lock, root, members }, packages) => {
  const whole = () => `whole:${sha(`${lock}\n--\n${root}`)}`;
  try {
    const parsedLock = toml(lock);
    const rootManifest = toml(root);
    const entries = parsedLock.package ?? [];
    const byName = new Map();
    for (const p of entries) byName.set(p.name, [...(byName.get(p.name) ?? []), p]);
    const manifestOf = new Map(); // workspace package name -> its manifest
    for (const text of Object.values(members)) {
      const manifest = toml(text);
      if (manifest.package?.name) manifestOf.set(manifest.package.name, manifest);
    }
    const seen = new Set();
    const pending = packages.flatMap((name) => {
      if (!byName.has(name)) throw new Error(`Cargo.lock has no package ${name}`);
      return byName.get(name);
    });
    while (pending.length) {
      const p = pending.pop();
      if (seen.has(p)) continue;
      seen.add(p);
      for (const dep of p.dependencies ?? []) pending.push(...candidates(byName, dep));
    }
    const lockLines = [...seen]
      .map((p) => canonical({ ...p, dependencies: [...(p.dependencies ?? [])].toSorted() }))
      .toSorted();
    const workspace = rootManifest.workspace ?? {};
    const taken = { deps: new Set(), packageFields: false, lints: false };
    for (const p of seen) {
      const manifest = manifestOf.get(p.name);
      if (!manifest || p.source) continue;
      const from = inherited(manifest);
      from.deps.forEach((d) => taken.deps.add(d));
      taken.packageFields ||= from.packageFields;
      taken.lints ||= from.lints;
    }
    const rootSlice = {
      dependencies: Object.fromEntries([...taken.deps].toSorted().map((d) => [d, workspace.dependencies?.[d] ?? null])),
      package: taken.packageFields ? (workspace.package ?? null) : null,
      lints: taken.lints ? (workspace.lints ?? null) : null,
      // `[workspace]` itself (resolver, metadata) changes feature unification and every build; the member list and the inherited tables do not
      workspace: Object.fromEntries(
        Object.entries(workspace).filter(
          ([k]) => !['members', 'exclude', 'dependencies', 'package', 'lints'].includes(k),
        ),
      ),
      profile: rootManifest.profile ?? null,
      patch: rootManifest.patch ?? null,
      replace: rootManifest.replace ?? null,
    };
    return sha(
      canonical({ version: 1, lockVersion: parsedLock.version ?? null, packages: lockLines, root: rootSlice }),
    );
  } catch {
    return whole();
  }
};

/** The slice of `packages` in the workspace at `root` (default: this one). A member manifest that cannot be read counts as a failure: the whole files. */
export const sliceInWorkspace = (packages, root = ROOT) => {
  const lock = readFileSync(join(root, 'Cargo.lock'), 'utf8');
  const rootText = readFileSync(join(root, 'Cargo.toml'), 'utf8');
  try {
    const members = {};
    for (const dir of workspaceMembers(root)) members[dir] = readFileSync(join(root, dir, 'Cargo.toml'), 'utf8');
    return sliceOf({ lock, root: rootText, members }, packages);
  } catch {
    return `whole:${sha(`${lock}\n--\n${rootText}`)}`;
  }
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const packages = process.argv.slice(2);
  if (!packages.length) throw new Error('usage: cargo-lock-slice.mjs PACKAGE...');
  console.log(sliceInWorkspace(packages));
}
