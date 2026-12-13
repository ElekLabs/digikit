import { spawnSync } from 'node:child_process';
// The capabilities a TypeScript source reads (`capabilities: [..]` of a runtimeAcceptance record, docs/TESTING.md "Capabilities in selection"):
// the names read as `<x>.capabilities.<name>` or `<x>.capabilities?.<name>` (the typed reader of the device data, `deviceProfile(device).capabilities`),
// and the places that read the table in a form no name can be told from (`const { card } = x.capabilities`, `x.capabilities[name]`, `x.capabilities` passed on).
const READ = /\.capabilities\??\.(\w+)/g;
const OPAQUE = /\.capabilities\b(?!\??\.\w|\s*[(:])|\bcapabilities\??\[/g;

/** `{ names: Set, opaque: [text of the place] }` of one source text. */
export const capabilityReads = (text) => ({
  names: new Set([...text.matchAll(READ)].map((m) => m[1])),
  opaque: [...text.matchAll(OPAQUE)].map((m) =>
    text.slice(Math.max(0, m.index - 20), m.index + 30).replace(/\s+/g, ' '),
  ),
});

const NON_TS = ['*.rs', '*.c', '*.h', '*.py'];

/**
 * The predicate `name -> boolean` for a capability that non-TypeScript code reads: a Rust, C or Python source tracked in `root` that accesses it (`.name`
 * or the quoted key `"name"`). The reads of the device profile in the emulator, patchkit and the tools live there, and nothing in a TypeScript record's
 * closure sees them, so a change of such a capability cannot be narrowed to the records that declare it (device-tables.mjs `changedSets`). Cached per name.
 */
export const readOutsideTs = (root) => {
  const cache = new Map();
  return (name) => {
    if (!cache.has(name)) {
      const r = spawnSync('git', ['grep', '-lE', `\\.${name}\\b|"${name}"`, '--', ...NON_TS], {
        cwd: root,
        encoding: 'utf8',
      });
      cache.set(name, r.status === 0 && r.stdout.trim() !== '');
    }
    return cache.get(name);
  };
};
