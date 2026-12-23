import { createHash } from 'node:crypto';
import fs from 'node:fs';

/**
 * A file is remembered only when its mtime is older than the moment of reading by this much (git's rule for its index). The coarsest
 * tick we meet is 2 s (FAT; HFS+ is 1 s, ext4 a few ms), so a rewrite of the same length within one tick of the earlier read cannot
 * keep an old hash.
 */
export const SAFE_MARGIN_MS = 2000;

/** Reads a whole file and gives its sha256 (hex). */
export type ReadSha = (file: string) => string;

export const readFileSha: ReadSha = (file) => {
  const hash = createHash('sha256');
  const fd = fs.openSync(file, 'r');
  try {
    const buf = Buffer.alloc(1 << 20);
    for (let n; (n = fs.readSync(fd, buf, 0, buf.length, null)) > 0;) hash.update(buf.subarray(0, n));
  } finally {
    fs.closeSync(fd);
  }
  return hash.digest('hex');
};

/** The sha256 of files, remembered per path, size and mtime, and only for a file whose mtime is safely in the past. */
export class FileHashes {
  readonly #known = new Map<string, { sig: string; sha: string }>();
  readonly #read: ReadSha;
  readonly #now: () => number;

  constructor(read: ReadSha = readFileSha, now: () => number = Date.now) {
    this.#read = read;
    this.#now = now;
  }

  /** The sha256 (hex) of a file. The mtime is taken before the bytes are read. */
  sha(file: string): string {
    const stat = fs.statSync(file);
    const sig = `${stat.size}:${stat.mtimeMs}`;
    const known = this.#known.get(file);
    if (known?.sig === sig) return known.sha;
    const sha = this.#read(file);
    // an mtime in the future (clock skew) is as recent as one within the margin
    const age = this.#now() - stat.mtimeMs;
    if (age >= SAFE_MARGIN_MS) this.#known.set(file, { sig, sha });
    else this.#known.delete(file);
    return sha;
  }
}
