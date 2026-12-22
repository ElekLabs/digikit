// Whether a Cargo.lock change moves a registry package. With cargo-resolution.mjs (features and dependencies as Cargo resolves them) it decides when a
// Cargo change only adds crates (docs/TESTING.md "Test subset").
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
