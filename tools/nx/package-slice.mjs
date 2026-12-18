// The part of a package.json that a task reads besides the packages it names: the hash of everything but the dependency tables and the version
// (`packageManager`, `engines`, `scripts`, the pnpm and override fields). A task names the packages it uses as `externalDependencies`, so a bump of
// another dependency of the file leaves it alone (docs/TESTING.md "Nx cache"). A Nx `runtime` input; run from the workspace root.
//
//   node tools/nx/package-slice.mjs [package.json]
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

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url))
  console.log(packageSlice(readFileSync(process.argv[2] ?? 'package.json', 'utf8')));
