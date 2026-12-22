// Whether a Cargo.lock or Cargo.toml change can move what the image is built from. A new crate reaches the image only through the source files that
// use it, and those select their own areas, so a change that only adds crates or dependencies selects nothing by itself (docs/TESTING.md "Test subset").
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

const DEPENDENCY_TABLES = ['dependencies', 'build-dependencies'];
const isTable = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);

/** Removes the dev-dependencies, and from each dependency table the keys that are not on both sides. Mutates both parsed manifests. */
const trimAdditions = (a, b) => {
  delete a['dev-dependencies'];
  delete b['dev-dependencies'];
  for (const table of DEPENDENCY_TABLES) {
    if ((a[table] !== undefined && !isTable(a[table])) || (b[table] !== undefined && !isTable(b[table]))) continue;
    const left = a[table] ?? {};
    const right = b[table] ?? {};
    for (const key of Object.keys(left)) if (!(key in right)) delete left[key];
    for (const key of Object.keys(right)) if (!(key in left)) delete right[key];
    if (Object.keys(left).length === 0) delete a[table];
    if (Object.keys(right).length === 0) delete b[table];
  }
  const ta = a.target;
  const tb = b.target;
  if (isTable(ta) && isTable(tb))
    for (const cfg of Object.keys(ta))
      if (cfg in tb && isTable(ta[cfg]) && isTable(tb[cfg])) trimAdditions(ta[cfg], tb[cfg]);
  for (const t of [ta, tb])
    if (isTable(t)) for (const cfg of Object.keys(t)) if (isTable(t[cfg])) delete t[cfg]['dev-dependencies'];
};

/**
 * @param {string | null} before the manifest text at the base; null when the file is absent there
 * @param {string | null} after the manifest text at the head; null when the file is absent there
 * @returns {boolean} true unless the only differences are dependency entries added or removed (or any dev-dependency change); a change to an existing
 * entry, to features, profile, patch, workspace, package or any other table counts. Unparseable text, or one side absent, counts as moved.
 */
export const manifestMoved = (before, after) => {
  if (before === null || after === null) return true;
  try {
    const a = toml(before);
    const b = toml(after);
    trimAdditions(a, b);
    return JSON.stringify(a) !== JSON.stringify(b);
  } catch {
    return true;
  }
};
