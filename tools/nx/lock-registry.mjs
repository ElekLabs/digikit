// Whether a Cargo.lock change moves a registry package. With cargo-resolution.mjs (features and dependencies as Cargo resolves them) it decides when a
// Cargo change only adds crates (docs/TESTING.md "Test subset").
import { isDeepStrictEqual } from 'node:util';
import { toml } from './cargo-lock-slice.mjs';

/** The registry packages of a lock text by name: name -> Map of `version source` -> checksum; throws on text that does not parse. */
const registryOf = (text) => {
  const found = new Map();
  for (const p of toml(text).package ?? []) {
    if (!p.source) continue;
    if (!found.has(p.name)) found.set(p.name, new Map());
    found.get(p.name).set(`${p.version} ${p.source}`, p.checksum ?? '');
  }
  return found;
};

const sameVersions = (a, b) => a.size === b.size && [...a].every(([key, sum]) => b.get(key) === sum);

/**
 * @param {string | null} before the lock text at the base; null when the file is absent there
 * @param {string | null} after the lock text at the head; null when the file is absent there
 * @returns {boolean} true when a registry name present on both sides changed its versions, or the source or checksum of a version; a name that is
 * new or removed, new or removed dependency edges and path crate changes are not moves. Unparseable text counts as moved; one side absent counts as
 * moved when the other has registry packages.
 */
export const registryMoved = (before, after) => {
  try {
    const a = before === null ? new Map() : registryOf(before);
    const b = after === null ? new Map() : registryOf(after);
    if (before === null || after === null) return a.size + b.size > 0;
    return [...a].some(([name, versions]) => b.has(name) && !sameVersions(versions, b.get(name)));
  } catch {
    return true;
  }
};

const DEPENDENCY_TABLES = ['dependencies', 'build-dependencies', 'dev-dependencies'];
const isTable = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

/** A parsed manifest without what the resolution judges: every dependency table (also under `target.*`), `workspace.dependencies` and the member lists. */
const withoutDependencies = (manifest) => {
  const rest = structuredClone(manifest);
  for (const name of DEPENDENCY_TABLES) delete rest[name];
  for (const target of Object.values(rest.target ?? {}))
    if (isTable(target)) for (const name of DEPENDENCY_TABLES) delete target[name];
  if (isTable(rest.workspace))
    for (const name of ['dependencies', 'members', 'exclude', 'default-members']) delete rest.workspace[name];
  return rest;
};

/**
 * @param {string | null} before the manifest text at the base; null when the file is new
 * @param {string | null} after the manifest text at the head; null when the file is removed
 * @returns {boolean} true when anything but dependency tables (and workspace member lists) differs: profiles, lints, edition, rust-version, resolver,
 * `[lib]`/`[[bin]]`/`build`, `[features]` definitions, `[patch]`/`[replace]`, `[workspace.package]`. Cargo's resolved graph does not show these, so
 * the dependency tables are left to the resolution (cargo-resolution.mjs). A new or removed file moves no setting of an existing crate. Unparseable
 * text counts as moved.
 */
export const manifestSettingsMoved = (before, after) => {
  if (before === null || after === null) return false;
  try {
    return !isDeepStrictEqual(withoutDependencies(toml(before)), withoutDependencies(toml(after)));
  } catch {
    return true;
  }
};
