// The cache status of a gate selection (`test-subset --why`, `gate --explain`): per selected task, whether its task hash on HEAD is in the
// local Nx cache or the shared remote cache (a hit: Nx replays it, so a catch-up after a main merge is the same gate command rerun), and
// the tasks that would rerun. Decision logic only; the hashes come from task-hash.mjs, the remote lookup from cache-probe.mjs.

/** `{ id: 'hit' | 'rerun' }`: a hit when the task's hash is known and `inCache(hash)`; no hash (task not in the graph) reads as rerun. */
export const statusOf = (ids, hashes, inCache) =>
  Object.fromEntries(ids.map((id) => [id, hashes[id] && inCache(hashes[id]) ? 'hit' : 'rerun']));

/** The report lines: one per task, then the totals. */
export const cacheLines = (status) => {
  const ids = Object.keys(status);
  const hits = ids.filter((id) => status[id] === 'hit').length;
  return [
    ...ids.map((id) => `  cache ${status[id] === 'hit' ? 'hit  ' : 'rerun'} ${id}`),
    `test:subset: cache on this head: ${hits} hits, ${ids.length - hits} reruns of ${ids.length} tasks`,
  ];
};

/** The ids that rerun. */
export const reruns = (status) => Object.keys(status).filter((id) => status[id] === 'rerun');
