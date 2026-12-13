// The store of trained profiles, shared by every worktree of the clone: `<git common dir>/pgo-profiles/<device>/<triple>/`.
//   profiles/<sha>.profdata   merged profile, named by its content
//   by-key/<key>.json         the record of the training for one key (`trained_at`, `components`, `profdata.path`)
//   manifest.json             the record of the last main-tree training (a fallback for records without `trained_at`)
//   current.profdata          link to the newest usable profile
import { basename, join, relative } from 'node:path';
import { pickNewest } from './newest-record.mjs';

export class ProfileStore {
  #root;
  #triple;
  #files;

  /** @param {{ root: string, triple: string, files: import('./node-files.mjs').NodeFiles }} options  `root`: the `pgo-profiles` directory */
  constructor({ root, triple, files }) {
    this.#root = root;
    this.#triple = triple;
    this.#files = files;
  }

  /** @returns {string} the directory of the profiles of a training target */
  directory(device) {
    return join(this.#root, device, this.#triple);
  }

  /** @returns {string} the profile file of a record: the same name in the store when it is there (a record may name a path of an older location), else the recorded path */
  profilePath(device, record) {
    const recorded = String(record.profdata.path);
    const local = join(this.directory(device), 'profiles', basename(recorded));
    return this.#files.isFile(local) ? local : recorded;
  }

  /** @returns {object | undefined} the record of the profile trained for exactly `key` */
  findByKey(device, key) {
    return this.#files.readJson(join(this.directory(device), 'by-key', `${key}.json`));
  }

  /** @returns {object | undefined} the newest usable record of a device (see pickNewest); undefined only when the device has no profile at all */
  findNewest(device) {
    const dir = this.directory(device);
    const file = join(dir, 'manifest.json');
    const recorded = this.#files.readJson(file);
    const manifest = recorded && {
      record: recorded,
      time: typeof recorded.trained_at === 'number' ? recorded.trained_at : this.#fileTime(file),
    };
    const candidates = [];
    for (const name of this.#files.list(join(dir, 'by-key'))) {
      if (!name.endsWith('.json')) continue;
      const path = join(dir, 'by-key', name);
      const record = this.#files.readJson(path);
      if (!record?.profdata || !this.#files.isFile(this.profilePath(device, record))) continue;
      candidates.push({
        record,
        trainedAt: typeof record.trained_at === 'number' ? record.trained_at : 0,
        fileTime: this.#fileTime(path),
      });
    }
    return pickNewest(manifest, candidates);
  }

  #fileTime(path) {
    try {
      return this.#files.stamp(path).mtimeMs / 1000;
    } catch {
      return 0;
    }
  }

  /**
   * Point `current.profdata` at `profile` (relative when it lies in the target's directory), or remove the link without one. Atomic.
   * @returns {{ link: string, target: string } | undefined} what was linked
   */
  linkCurrent(device, profile) {
    const link = join(this.directory(device), 'current.profdata');
    if (!profile || !this.#files.exists(profile)) {
      this.#files.remove(link);
      return undefined;
    }
    let target = this.#files.realpath(profile);
    let base = this.directory(device);
    try {
      base = this.#files.realpath(base);
    } catch {}
    if (target.startsWith(`${base}/`)) target = relative(base, target);
    this.#files.linkAtomic(target, link);
    return { link, target };
  }
}
