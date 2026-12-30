// The one reader of an address map file for the TypeScript tools that show names to people (profile report, module cost, coverage).
//
// `patchkit pack --addrmap X.addrmap.json` writes the map with the canonical names of what the compiler named (`@<hash>`: a move of code
// leaves the map as it was, so it is an input of a test key) and, beside it, `X.addrmap.names.json` with the compiler's readable names.
// This reader puts them back when the sidecar belongs to the map (the SHA-256 of the map's text). Without a match the canonical names stay,
// and one line on stderr says so. The same rule as `AddrMap::read` of `packages/dkaddrmap` (which `patchkit addr` and so the Python tools use).
import { createHash } from 'node:crypto';
import fs from 'node:fs';

export const NAMES_FORMAT = 'dk-addrmap-names';

interface AddrNames {
  format: string;
  map_sha256: string;
  names: Record<string, string>;
}

let said = false;

/** `x.addrmap.json` -> `x.addrmap.names.json`; undefined for another file name. */
export const namesFileOf = (file: string): string | undefined =>
  file.endsWith('.addrmap.json') ? `${file.slice(0, -'.addrmap.json'.length)}.addrmap.names.json` : undefined;

/** The map file with the compiler's names, when its sidecar is there and belongs to it; the canonical names, with one line on stderr, when it is not. */
export function readAddrMap<T extends object>(file: string): T {
  const text = fs.readFileSync(file, 'utf8');
  const map = JSON.parse(text) as T;
  const entries = (map as { entries?: { name: string }[] }).entries ?? [];
  if (!entries.some((e) => e.name.startsWith('@'))) return map;
  const side = namesFileOf(file);
  const names = side && fs.existsSync(side) ? (JSON.parse(fs.readFileSync(side, 'utf8')) as AddrNames) : undefined;
  if (names?.format === NAMES_FORMAT && names.map_sha256 === createHash('sha256').update(text).digest('hex')) {
    for (const e of entries) e.name = names.names[e.name] ?? e.name;
  } else if (!said) {
    said = true;
    console.error(
      `addrmap: no names beside ${file} (missing, or of another build of the map): showing the canonical names (@ and a hash)`,
    );
  }
  return map;
}
