// Writes dist/bytes/core-objects.sha256: one line per committed core object (tracked build/*.dko.json) with the
// SHA-256 of its file. An object holds only content (the hash of the sources and the compiler flags are its provenance sidecar `.dko.prov.json`), so a comment edit
// that changes no code leaves the object's bytes alone. The patched image is a function of these objects, the core
// manifests, the device files and ports, the patchkit binary and the firmware; device tasks hash all of them, so every
// `--modules` combination of core roots is covered and a rebuild with the same object bytes changes no key.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { objectHash } from './object-hash.mjs';
import { trackedObjects } from './tracked-objects.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const lines = [...trackedObjects(root)]
  .filter(([, { category }]) => category === 'core')
  .map(([file]) => file)
  .sort()
  .map((file) => `${file} ${objectHash(join(root, file))}`);
mkdirSync(join(root, 'dist/bytes'), { recursive: true });
writeFileSync(join(root, 'dist/bytes/core-objects.sha256'), `${lines.join('\n')}\n`);
