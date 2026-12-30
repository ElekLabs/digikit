// The old experiment output of a device's state directory (`out/native/pgo/<device>/<triple>/`): the raw profiles of a training that did not finish, the
// per-run output directories and the benchmark directories of earlier tools. The trained profiles are not here: the store evicts those (profile-publisher.mjs).
import { join } from 'node:path';

const DAY_SECONDS = 86400;
const KEEP_DAYS = 14;
// Directories directly in a state directory that no command reads back (`train-N` is written by a training; the others by older tools).
const NAMES = /^(bench-.*|ab-.*|control-target|raw-.*|train-\d+|target|instrument-target)$/;

/**
 * The experiment directories to remove: the names nothing reads back whose newest file is older than KEEP_DAYS, so what a running process writes stays.
 * @param {{ name: string, newest: number }[]} entries directories of the state directory, `newest`: the newest modification time inside, in seconds
 * @param {number} now seconds
 * @param {number} [days] the age from which a directory is stale
 * @returns {string[]} the names to remove
 */
export const staleExperiments = (entries, now, days = KEEP_DAYS) =>
  entries.filter((e) => NAMES.test(e.name) && now - e.newest >= days * DAY_SECONDS).map((e) => e.name);

export class ExperimentOutput {
  #files;
  #now;
  #stateDirs;

  /**
   * @param {{ files: import('./node-file-system.mjs').NodeFileSystem, now: () => number, stateDirs: () => string[] }} options
   *   `now`: wall seconds; `stateDirs`: every state directory (one per training target)
   */
  constructor({ files, now, stateDirs }) {
    this.#files = files;
    this.#now = now;
    this.#stateDirs = stateDirs;
  }

  /**
   * Remove the old experiment directories of `stateDir`; symbolic links are removed, never followed.
   * @param {{ days?: number, dryRun?: boolean }} [options]  `dryRun`: remove nothing, only name what would go
   * @returns {string[]} the removed names
   */
  clean(stateDir, { days = KEEP_DAYS, dryRun = false } = {}) {
    const dirs = this.#files
      .entries(stateDir)
      .filter((e) => e.kind !== 'file' && NAMES.test(e.name))
      .map((e) => ({ name: e.name, newest: this.#files.newestMtime(join(stateDir, e.name)) / 1000 }));
    const gone = staleExperiments(dirs, this.#now(), days);
    if (!dryRun) for (const name of gone) this.#files.removeTree(join(stateDir, name));
    return gone;
  }

  /** The same for every state directory. @returns {string[]} the paths removed (or, for a dry run, that would be) */
  cleanAll(options) {
    return this.#stateDirs().flatMap((dir) => this.clean(dir, options).map((name) => join(dir, name)));
  }
}
