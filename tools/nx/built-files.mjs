// Prints one sha256 hex line over the files that match the given workspace globs: the key input for a built file (`built` in
// device-test-keys.mjs). The built files are gitignored (dist/, apps/web/public/*.wasm), so Nx's file inputs never see them, and
// `dependentTasksOutputFiles` sees them only while the dependency tasks are in the task graph; the gate runs its device chain with
// them excluded. A runtime input reads the files on disk in both shapes. A missing file hashes as an empty match list.
import { globSync, statSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sha256File, sha256Of } from './digest.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

/** The lines `<path> <sha256>` of the files under `root` matching `globs`, sorted. */
export const builtFileLines = (globs, base = root) =>
  globs
    .flatMap((glob) => globSync(glob, { cwd: base }))
    .filter((path) => statSync(resolve(base, path)).isFile())
    .sort()
    .map((path) => `${path} ${sha256File(resolve(base, path))}`);

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  console.log(sha256Of(builtFileLines(process.argv.slice(2)).join('\n')));
}
