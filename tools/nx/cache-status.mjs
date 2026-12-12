// The cache status of a gate selection (`test-subset --why`, `gate --explain`): per selected task, whether its task hash on HEAD is in the
// local Nx cache or the shared remote cache (a hit: Nx replays it, so a catch-up after a main merge is the same gate command rerun), and
// the tasks that would rerun. Decision logic only; the hashes come from task-hash.mjs, the remote lookup from cache-probe.mjs.

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

/**
 * `{ id: 'hit' | 'rerun' | 'unknown' }`: a hit when the task's hash is known and `inCache(hash)` is true; no hash (task not in the graph)
 * reads as rerun. `inCache` answers true, false, or undefined when the lookup could not tell (unknown).
 */
export const statusOf = (ids, hashes, inCache) =>
  Object.fromEntries(
    ids.map((id) => {
      if (!hashes[id]) return [id, 'rerun'];
      const found = inCache(hashes[id]);
      return [id, found === undefined ? 'unknown' : found ? 'hit' : 'rerun'];
    }),
  );

/**
 * The local Nx cache directory as Nx resolves it: `NX_CACHE_DIRECTORY`, then `cacheDirectory` of nx.json, then `.nx/cache`; null when
 * nx.json cannot be read or parsed (the local status is then unknown). Relative paths are taken from `root`.
 */
export const localCacheDir = (root, env = process.env, read = (f) => readFileSync(f, 'utf8')) => {
  let dir = env.NX_CACHE_DIRECTORY;
  if (!dir) {
    try {
      dir = JSON.parse(read(resolve(root, 'nx.json'))).cacheDirectory;
    } catch {
      return null;
    }
  }
  return resolve(root, dir || '.nx/cache');
};

/** The task hashes in the output of task-hash.mjs (its last line, a JSON object), or null when it is not one. */
export const parseHashes = (stdout) => {
  try {
    const value = JSON.parse(String(stdout).trim().split('\n').at(-1));
    return value && typeof value === 'object' && !Array.isArray(value) ? value : null;
  } catch {
    return null;
  }
};

/** The report lines: one per task, then the totals. */
export const cacheLines = (status) => {
  const ids = Object.keys(status);
  const count = (kind) => ids.filter((id) => status[id] === kind).length;
  const unknown = count('unknown');
  const label = { hit: 'hit    ', rerun: 'rerun  ', unknown: 'unknown' };
  return [
    ...ids.map((id) => `  cache ${label[status[id]]} ${id}`),
    `test:subset: cache on this head: ${count('hit')} hits, ${count('rerun')} reruns${unknown ? `, ${unknown} unknown` : ''} of ${ids.length} tasks`,
  ];
};

/** The ids that rerun; an unknown one counts as a rerun in the estimate. */
export const reruns = (status) => Object.keys(status).filter((id) => status[id] !== 'hit');
