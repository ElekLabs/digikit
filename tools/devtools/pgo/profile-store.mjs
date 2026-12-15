// The store of trained profiles, shared by every worktree of the clone: `<git common dir>/pgo-profiles/<device>/<triple>/`.
//   profiles/<sha>.profdata   merged profile, named by its content
//   by-key/<key>.json         the record of the training for one key (`trained_at`, `trained_commit`, `on_main`, `components`, `profdata.path`)
//   manifest.json             the record of the last main-tree training (a fallback for records without `trained_at`)
//   current.profdata          link to the newest usable profile
import { basename, join, relative } from 'node:path';

/**
 * The newest record: the by-key record with the latest training time, or the shared manifest when no by-key record is newer. A record from before the
 * time was recorded counts as oldest; a manifest without one counts as written when its file was (`manifest.time`). Equal times go by file time.
 * @param {{ record: object, time: number } | undefined} manifest the shared manifest.json and when it was trained (0 when unknown)
 * @param {{ record: object, trainedAt: number, fileTime: number }[]} candidates the by-key records whose profile file exists, in listing order
 * @returns {object | undefined} the record, or undefined when there is none at all
 */
export const pickNewest = (manifest, candidates) => {
  let newest;
  for (const c of candidates) {
    if (!newest || c.trainedAt > newest.trainedAt || (c.trainedAt === newest.trainedAt && c.fileTime > newest.fileTime))
      newest = c;
  }
  if (!manifest) return newest?.record;
  return newest && newest.trainedAt > manifest.time ? newest.record : manifest.record;
};

/**
 * Whether a record was trained from a commit on origin/main (the trainer records `on_main` and `trained_commit`). A record without the field was seeded
 * or trained from main. The fallback profile of a stale key is chosen among these only: a new profile path changes the `-Cprofile-use` flag text and
 * recompiles every crate in every lane, so a branch's training must not become everyone's newest. An exact key match is used whatever its origin.
 * A record with `trained_commit` but no `on_main` is decided by `ancestry(commit)` (git is-ancestor of origin/main), asked only then.
 */
export const isOnMain = (record, ancestry) => {
  if (typeof record.on_main === 'boolean') return record.on_main;
  return typeof record.trained_commit === 'string' ? ancestry(record.trained_commit) : true;
};

export class ProfileStore {
  #root;
  #triple;
  #files;
  #ancestry;
  #ancestors = new Map();

  /**
   * @param {{ root: () => string, triple: string, files: import('./node-file-system.mjs').NodeFileSystem, ancestry?: (commit: string) => boolean }} options
   *   `root`: the `pgo-profiles` directory, asked on first use; `ancestry`: whether a commit is on origin/main, asked on first use of a record that needs it
   */
  constructor({ root, triple, files, ancestry = () => true }) {
    this.#root = root;
    this.#triple = triple;
    this.#files = files;
    this.#ancestry = ancestry;
  }

  /** @returns {boolean} whether the record counts as trained from main (the one rule: isOnMain, with the injected ancestry query, asked once per commit) */
  isOnMain(record) {
    return isOnMain(record, (commit) => {
      if (!this.#ancestors.has(commit)) this.#ancestors.set(commit, this.#ancestry(commit));
      return this.#ancestors.get(commit);
    });
  }

  /** @returns {boolean} whether the device has any record at all (a manifest or a by-key record), from any origin */
  hasRecords(device) {
    const dir = this.directory(device);
    return (
      Boolean(this.#files.readJson(join(dir, 'manifest.json'))) ||
      this.#files.list(join(dir, 'by-key')).some((name) => name.endsWith('.json'))
    );
  }

  /** @returns {string} the directory of the profiles of a training target */
  directory(device) {
    return join(this.#root(), device, this.#triple);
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

  /** @returns {object | undefined} the newest usable record trained from main (see pickNewest, isOnMain); undefined only when the device has no profile at all */
  findNewest(device) {
    return this.#newest(device, true);
  }

  /** The newest record, from any origin (`mainOnly`: only the records trained from a commit on origin/main, see `isOnMain`). */
  #newest(device, mainOnly) {
    const dir = this.directory(device);
    const file = join(dir, 'manifest.json');
    const recorded = this.#files.readJson(file);
    const manifest = recorded?.profdata &&
      (!mainOnly || this.isOnMain(recorded)) &&
      this.#files.isFile(this.profilePath(device, recorded)) && {
        record: recorded,
        time: typeof recorded.trained_at === 'number' ? recorded.trained_at : this.#fileTime(file),
      };
    const candidates = [];
    for (const name of this.#files.list(join(dir, 'by-key'))) {
      if (!name.endsWith('.json')) continue;
      const path = join(dir, 'by-key', name);
      const record = this.#files.readJson(path);
      if (
        !record?.profdata ||
        (mainOnly && !this.isOnMain(record)) ||
        !this.#files.isFile(this.profilePath(device, record))
      )
        continue;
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
   * Point `current.profdata` at the newest profile of the device, or remove the link when there is none: no key, no policy, so a shared link
   * never goes because of one lane's environment.
   * @returns {{ link: string, target: string } | undefined} what was linked
   */
  linkNewest(device) {
    const record = this.findNewest(device);
    return this.linkCurrent(device, record && this.profilePath(device, record));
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
