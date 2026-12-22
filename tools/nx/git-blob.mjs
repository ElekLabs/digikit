// The git blob id of a file's bytes (`git hash-object`), computed here so a selection needs no process per object.
import { createHash } from 'node:crypto';

export const sha1OfBlob = (bytes) => createHash('sha1').update(`blob ${bytes.length}\0`).update(bytes).digest('hex');
