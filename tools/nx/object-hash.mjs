// The hash of a committed core object: its file bytes. An object holds only its content (provenance, the hash of the sources and the compiler
// flags, is the sidecar `x.dko.prov.json` next to it), so the bytes change when the content does. Used by device-bytes.mjs.
import { readFileSync } from 'node:fs';
import { sha256Of } from './digest.mjs';

export const objectHash = (path) => sha256Of(readFileSync(path));
