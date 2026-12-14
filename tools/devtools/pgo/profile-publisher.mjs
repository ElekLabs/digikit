// Publishes a training into the store (`<git common dir>/pgo-profiles/<device>/<triple>/`, layout in profile-store.mjs): merges the raw profiles of the
// runs, stores the merged profile under its content name, writes the by-key record, evicts old keys and points `current.profdata` at the newest profile.
import { join } from 'node:path';

const KEEP = 4; // by-key records kept per device (tools/devtools/store.py KEEP)
const FRESH_SECONDS = 3600; // a record or profile used less than this long ago is never evicted (store.py FRESH_SECONDS)

/**
 * The by-key records to remove: keeps the KEEP most recently used, the pinned keys and every record younger than FRESH_SECONDS.
 * @param {{ name: string, used: number }[]} records by-key files, `used`: modification time in seconds
 * @param {Set<string>} pinned keys that stay (the one just trained)
 * @returns {string[]} the file names to remove
 */
export const staleRecords = (records, pinned, now) =>
  [...records]
    .sort((a, b) => b.used - a.used || (a.name < b.name ? 1 : -1))
    .filter((r, rank) => rank >= KEEP && !pinned.has(r.name.replace(/\.json$/, '')) && now - r.used >= FRESH_SECONDS)
    .map((r) => r.name);

/**
 * The profile files that no kept record names and that are not fresh (a tmp file starts with a dot and is never removed here).
 * @param {{ name: string, used: number }[]} profiles
 */
export const unusedProfiles = (profiles, kept, now) =>
  profiles
    .filter((p) => !p.name.startsWith('.') && !kept.has(p.name) && now - p.used >= FRESH_SECONDS)
    .map((p) => p.name);

export class ProfilePublisher {
  #store;
  #files;
  #toolchain;
  #exec;
  #now;

  /** @param {{ store: import('./profile-store.mjs').ProfileStore, files: import('./node-file-system.mjs').NodeFileSystem, toolchain: import('./toolchain.mjs').Toolchain,
   *   exec: (argv: string[]) => { status: number | null, stderr: string }, now: () => number }} options  `now`: wall seconds */
  constructor({ store, files, toolchain, exec, now }) {
    this.#store = store;
    this.#files = files;
    this.#toolchain = toolchain;
    this.#exec = exec;
    this.#now = now;
  }

  /**
   * Merge the `.profraw` files of `rawDir` and store the result under its content name; the raw directory is removed.
   * @returns {{ path: string, sha256: string, size: number, merge: string[] }}
   */
  publish(device, rawDir) {
    const raws = this.#files
      .list(rawDir)
      .filter((n) => n.endsWith('.profraw'))
      .map((n) => join(rawDir, n));
    if (!raws.length) throw new Error('training produced no .profraw files');
    const merged = join(rawDir, 'merged.profdata');
    const merge = [this.#toolchain.profdata(), 'merge', '-o', merged];
    const done = this.#exec([...merge, ...raws]);
    if (done.status !== 0) throw new Error(`llvm-profdata merge failed:\n${(done.stderr ?? '').slice(-1500)}`);
    const sha256 = this.#files.sha256(merged);
    const path = join(this.#store.directory(device), 'profiles', `${sha256}.profdata`);
    this.#files.copyAtomic(merged, path);
    this.#files.removeTree(rawDir);
    return { path, sha256, size: Number(this.#files.stamp(path).size), merge };
  }

  /** Write the by-key record, evict old keys, and point the shared link at the newest profile. @returns {string[]} the evicted keys */
  record(device, record) {
    const dir = this.#store.directory(device);
    this.#files.writeAtomic(join(dir, 'by-key', `${record.key}.json`), `${JSON.stringify(record, null, 2)}\n`);
    const evicted = this.#evict(device, record.key);
    this.#store.linkNewest(device);
    return evicted;
  }

  #evict(device, keepKey) {
    const dir = this.#store.directory(device);
    const now = this.#now();
    const used = (path) => {
      try {
        return this.#files.stamp(path).mtimeMs / 1000;
      } catch {
        return undefined;
      }
    };
    const stamped = (sub, keep) =>
      this.#files
        .list(join(dir, sub))
        .filter(keep)
        .map((name) => ({ name, used: used(join(dir, sub, name)) }))
        .filter((e) => e.used !== undefined);
    const manifestKey = String(this.#files.readJson(join(dir, 'manifest.json'))?.key);
    const gone = staleRecords(
      stamped('by-key', (n) => n.endsWith('.json')),
      new Set([keepKey, manifestKey]),
      now,
    );
    if (!gone.length) return [];
    for (const name of gone) this.#files.remove(join(dir, 'by-key', name));
    const kept = new Set();
    for (const name of this.#files.list(join(dir, 'by-key')).filter((n) => n.endsWith('.json')))
      kept.add(this.#profileName(this.#files.readJson(join(dir, 'by-key', name))));
    kept.add(this.#profileName(this.#files.readJson(join(dir, 'manifest.json'))));
    for (const name of unusedProfiles(
      stamped('profiles', () => true),
      kept,
      now,
    ))
      this.#files.remove(join(dir, 'profiles', name));
    return gone.map((n) => n.replace(/\.json$/, ''));
  }

  #profileName(record) {
    const path = record?.profdata?.path;
    return path ? String(path).split('/').pop() : undefined;
  }
}
