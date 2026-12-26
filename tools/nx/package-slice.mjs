// The part of a package.json or pnpm-workspace.yaml that a task reads besides the packages it names (docs/TESTING.md "JS tool inputs"). A task
// names the packages it uses as `externalDependencies`, and Nx hashes their resolved versions from pnpm-lock.yaml, so what only steers the
// resolution is left out. A Nx `runtime` input; run from the workspace root.
// - package.json: everything but the dependency tables and the version (`packageManager`, `engines`, `scripts`, the pnpm fields);
// - pnpm-workspace.yaml: every top-level setting but `RESOLUTION_SETTINGS`, without comments.
//
//   node tools/nx/package-slice.mjs [package.json | pnpm-workspace.yaml]
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const TABLES = ['dependencies', 'devDependencies', 'optionalDependencies', 'version'];

const sorted = (value) =>
  JSON.stringify(value, (_, v) =>
    v && typeof v === 'object' && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).toSorted(([a], [b]) => (a < b ? -1 : 1)))
      : v,
  );

// The settings of pnpm-workspace.yaml whose whole effect is in pnpm-lock.yaml (which versions, edges and patches are installed, and which
// folders are importers). A setting that is not here is hashed.
const RESOLUTION_SETTINGS = [
  'catalog',
  'catalogs',
  'minimumReleaseAge',
  'minimumReleaseAgeExclude',
  'overrides',
  'packageExtensions',
  'packages',
  'patchedDependencies',
];

/** sha256 of the top-level blocks of a pnpm-workspace.yaml that are no resolution setting. */
export const workspaceSlice = (text) => {
  const kept = [];
  let keep = true;
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim() || line.trimStart().startsWith('#')) continue;
    // A new setting starts at column 0; an indented line or a list item belongs to the one above it.
    if (!/^[\s-]/.test(line)) keep = !RESOLUTION_SETTINGS.includes(line.split(':')[0].replace(/^['"]|['"]$/g, ''));
    if (keep) kept.push(line);
  }
  return createHash('sha256').update(kept.join('\n')).digest('hex');
};

/** sha256 of the package.json text without its dependency tables and version; the hash of the whole text when it is not JSON. */
export const packageSlice = (text) => {
  try {
    const manifest = JSON.parse(text);
    for (const table of TABLES) delete manifest[table];
    return createHash('sha256').update(sorted(manifest)).digest('hex');
  } catch {
    return `whole:${createHash('sha256').update(text).digest('hex')}`;
  }
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const file = process.argv[2] ?? 'package.json';
  const slice = file.endsWith('.yaml') ? workspaceSlice : packageSlice;
  console.log(slice(readFileSync(file, 'utf8')));
}
