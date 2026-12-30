// The file system the PGO code reads and writes, over node:fs. Every other module takes one as an argument (`files`), so its decisions can be tested
// with a fake that implements the same methods.
import { createHash } from 'node:crypto';
import {
  closeSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  readSync,
  readdirSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import { basename, dirname, join } from 'node:path';

/** @typedef {{ name: string, kind: 'file' | 'dir' | 'skip' }} Entry  `skip`: a symlink to a directory, which a tree walk does not follow */
/** @typedef {{ size: string, mtimeNs: string, mtimeMs: number }} Stamp */

export class NodeFileSystem {
  /** @param {string} path @returns {string | undefined} the text, or undefined when it cannot be read */
  readText(path) {
    try {
      return readFileSync(path, 'utf8');
    } catch {
      return undefined;
    }
  }

  /** @param {string} path @returns {any} the parsed JSON, or undefined when the file is missing or not JSON */
  readJson(path) {
    const text = this.readText(path);
    if (text === undefined) return undefined;
    try {
      return JSON.parse(text);
    } catch {
      return undefined;
    }
  }

  /** @param {string} dir @returns {string[]} the names in a directory, sorted; empty when it cannot be listed */
  list(dir) {
    try {
      return readdirSync(dir).toSorted();
    } catch {
      return [];
    }
  }

  /** @param {string} dir @returns {Entry[]} the entries of a directory with the kind a tree walk needs */
  entries(dir) {
    let found;
    try {
      found = readdirSync(dir, { withFileTypes: true });
    } catch {
      return [];
    }
    return found.map((e) => {
      if (e.isSymbolicLink()) return { name: e.name, kind: this.isDir(join(dir, e.name)) ? 'skip' : 'file' };
      return { name: e.name, kind: e.isDirectory() ? 'dir' : 'file' };
    });
  }

  isFile(path) {
    try {
      return statSync(path).isFile();
    } catch {
      return false;
    }
  }

  isDir(path) {
    try {
      return statSync(path).isDirectory();
    } catch {
      return false;
    }
  }

  exists(path) {
    return existsSync(path);
  }

  /** @param {string} path @returns {Stamp} size and modification time; throws ENOENT when the file is gone */
  stamp(path) {
    const st = statSync(path, { bigint: true });
    return { size: String(st.size), mtimeNs: String(st.mtimeNs), mtimeMs: Number(st.mtimeNs / 1000n) / 1000 };
  }

  /** @param {string} path @returns {number} the newest modification time in milliseconds of the path and everything below it; links are not followed */
  newestMtime(path) {
    let newest = 0;
    const visit = (entry) => {
      let st;
      try {
        st = lstatSync(entry);
      } catch {
        return;
      }
      newest = Math.max(newest, st.mtimeMs);
      if (st.isDirectory()) for (const name of this.list(entry)) visit(join(entry, name));
    };
    visit(path);
    return newest;
  }

  /** @param {string} path @returns {string} the sha256 hex of the content; throws ENOENT when the file is gone */
  sha256(path) {
    const hash = createHash('sha256');
    const fd = openSync(path, 'r'); // streamed: a ready image is larger than a Buffer can be
    try {
      const chunk = Buffer.allocUnsafe(1 << 24);
      for (let n = readSync(fd, chunk, 0, chunk.length, null); n > 0; n = readSync(fd, chunk, 0, chunk.length, null))
        hash.update(chunk.subarray(0, n));
    } finally {
      closeSync(fd);
    }
    return hash.digest('hex');
  }

  realpath(path) {
    return realpathSync(path);
  }

  /** Write `text` under its final name by one rename in the same directory: a reader sees the whole file or none. */
  writeAtomic(path, text) {
    mkdirSync(dirname(path), { recursive: true });
    const tmp = `${path}.${process.pid}.tmp`;
    try {
      writeFileSync(tmp, text);
      renameSync(tmp, path);
    } catch (error) {
      this.remove(tmp);
      throw error;
    }
  }

  /** Copy `source` to `path` under its final name by one rename in the target's directory. */
  copyAtomic(source, path) {
    mkdirSync(dirname(path), { recursive: true });
    const tmp = join(dirname(path), `.${basename(path)}.${process.pid}.tmp`);
    try {
      copyFileSync(source, tmp);
      renameSync(tmp, path);
    } catch (error) {
      this.remove(tmp);
      throw error;
    }
  }

  makeDir(dir) {
    mkdirSync(dir, { recursive: true });
  }

  /** Write `text` to `path` (a log: not atomic), creating its directory. */
  writeText(path, text) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
  }

  /** An empty directory at `dir`: whatever was there is removed. */
  resetDir(dir) {
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
  }

  removeTree(dir) {
    rmSync(dir, { recursive: true, force: true });
  }

  /** Point the symlink `link` at `target` by one rename. */
  linkAtomic(target, link) {
    mkdirSync(dirname(link), { recursive: true });
    const tmp = `${link}.${process.pid}.tmp`;
    this.remove(tmp);
    symlinkSync(target, tmp);
    renameSync(tmp, link);
  }

  remove(path) {
    try {
      unlinkSync(path);
    } catch {}
  }
}
