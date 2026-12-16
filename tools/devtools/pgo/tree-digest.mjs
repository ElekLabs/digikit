// Digests of files and trees for the profile key. A tree digest is a sha256 over (relative path, file sha256) of the files of a top-down walk;
// file digests are memoised on (size, mtime) in a JSON cache that only saves time (it is shared by all lanes and written by rename).
import { createHash } from 'node:crypto';
import { join, relative } from 'node:path';

const SKIP_DIRS = new Set(['target', 'out', '.git', 'node_modules']); // `out`: output a test run leaves inside a crate (gitignored)
const SKIP_FILES = new Set(['.DS_Store']);
const ATTEMPTS = 3;
const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

export class TreeDigest {
  #files;
  #cachePath;
  #old = null;
  #fresh = {};

  /** @param {{ files: import('./node-file-system.mjs').NodeFileSystem, cachePath: string }} options */
  constructor({ files, cachePath }) {
    this.#files = files;
    this.#cachePath = cachePath;
  }

  /** @returns {string} the sha256 of a file, from the cache when its size and time are unchanged */
  file(path) {
    const stamp = this.#files.stamp(path);
    this.#old ??= this.#files.readJson(this.#cachePath) ?? {};
    const hit = this.#old[path];
    if (hit && hit[0] === stamp.size && hit[1] === stamp.mtimeNs) {
      this.#fresh[path] = hit;
      return hit[2];
    }
    const sha = this.#files.sha256(path);
    this.#fresh[path] = [stamp.size, stamp.mtimeNs, sha];
    return sha;
  }

  /** The files below `top` in the order of a top-down walk: a directory's files by name, then its subdirectories by name. */
  list(top) {
    const found = [];
    const walk = (dir) => {
      const entries = this.#files.entries(dir);
      const names = (kind, skip) =>
        entries
          .filter((e) => e.kind === kind && !skip.has(e.name))
          .map((e) => e.name)
          .toSorted(cmp);
      for (const name of names('file', SKIP_FILES)) found.push(join(dir, name));
      for (const name of names('dir', SKIP_DIRS)) walk(join(dir, name));
    };
    walk(top);
    return found;
  }

  /**
   * The digest of the tree `top` with paths relative to `base`; `skipTop` names top-level directories to leave out. Another lane may rewrite a shared
   * tree, so a file that vanishes before it is hashed makes the whole tree be listed and hashed again; a tree that still changes is an error,
   * never a partial digest.
   * @returns {{ digest: string, count: number }}
   */
  tree(top, base, skipTop = new Set()) {
    let gone = '';
    for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
      try {
        const outer = createHash('sha256');
        let count = 0;
        for (const path of this.list(top)) {
          const parts = relative(top, path).split('/');
          if (skipTop.has(parts[0]) && parts.length > 1) continue;
          outer.update(`${relative(base, path)}\0${this.file(path)}\n`);
          count += 1;
        }
        return { digest: outer.digest('hex'), count };
      } catch (error) {
        if (error?.code !== 'ENOENT') throw error;
        gone = error.path;
      }
    }
    throw new Error(
      `tree changing under a concurrent writer: ${top} (missing ${gone}) after ${ATTEMPTS} attempts; wait for the other writer and rerun`,
    );
  }

  /** @returns {{ digest: string, count: number }} the digest of the tree `top`, or `absent` when there is no such directory */
  treeIfPresent(top, base) {
    return top && this.#files.isDir(top) ? this.tree(top, base) : { digest: 'absent', count: 0 };
  }

  /** Write the cache when it changed; a lost update is acceptable (it is rebuilt). */
  save() {
    if (!this.#old || JSON.stringify(this.#fresh) === JSON.stringify(this.#old)) return;
    try {
      this.#files.writeAtomic(this.#cachePath, JSON.stringify(this.#fresh));
    } catch {}
  }
}
