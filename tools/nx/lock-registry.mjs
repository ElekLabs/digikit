// Whether a Cargo.lock change moved a registry package: a `[[package]]` with a `source` added, removed, or with a different version, source or
// checksum. A change to path crates only (added, removed, renamed, new dependency lists) selects no area by itself: those crates' own manifests and
// sources do (docs/TESTING.md "Test subset").
import { toml } from './cargo-lock-slice.mjs';

/** The registry packages of a lock text by `name version source` -> checksum; throws on text that does not parse. */
const registryOf = (text) => {
  const found = new Map();
  for (const p of toml(text).package ?? [])
    if (p.source) found.set(`${p.name} ${p.version} ${p.source}`, p.checksum ?? '');
  return found;
};

/** How many dependency edges from path crates reach each registry package name (an entry is "name", "name version" or "name version (source)"). */
const edgesOf = (text) => {
  const packages = toml(text).package ?? [];
  const registry = new Set(packages.filter((p) => p.source).map((p) => p.name));
  const counts = new Map();
  for (const p of packages) {
    if (p.source) continue;
    for (const dep of p.dependencies ?? []) {
      const name = String(dep).split(' ')[0];
      if (registry.has(name)) counts.set(name, (counts.get(name) ?? 0) + 1);
    }
  }
  return counts;
};

/**
 * @param {string | null} before the lock text at the base; null when the file is absent there
 * @param {string | null} after the lock text at the head; null when the file is absent there
 * @returns {boolean} true when a registry package moved; unparseable text counts as moved
 */
export const registryMoved = (before, after) => {
  try {
    const a = before === null ? new Map() : registryOf(before);
    const b = after === null ? new Map() : registryOf(after);
    if (a.size !== b.size) return true;
    if ([...a].some(([key, sum]) => b.get(key) !== sum)) return true;
    // A path crate that gains or loses a dependency on a registry package moves that crate's build; a rename keeps the counts.
    const ea = before === null ? new Map() : edgesOf(before);
    const eb = after === null ? new Map() : edgesOf(after);
    if (ea.size !== eb.size) return true;
    return [...ea].some(([name, n]) => eb.get(name) !== n);
  } catch {
    return true;
  }
};
