// The merge slot: `<git common dir>/merge-slot.json`, read if present (docs/TESTING.md "Machine status"). The writer is
// agreed elsewhere; this only reads: { "holder": "<session or lane>", "pr": N, "since": iso, "queue": [...] }.
// One queue entry as { by?, pr?, branch?, paused? }: the writer's objects, plain strings (a name) and numbers (a PR).
export const queueEntry = (e) => {
  if (e === null || e === undefined) return {};
  if (typeof e === 'number') return { pr: e };
  if (typeof e !== 'object') return { by: String(e) };
  return {
    by: e.by ? String(e.by) : undefined,
    pr: e.pr ?? undefined,
    branch: e.branch ? String(e.branch) : undefined,
    paused: e.paused ? true : undefined,
  };
};

export const readMergeSlot = ({ io, commonDir }) => {
  const text = commonDir ? io.read(`${commonDir}/merge-slot.json`) : undefined;
  if (text === undefined) return { state: 'unknown' };
  try {
    const j = JSON.parse(text);
    const since = Date.parse(j.since);
    return {
      state: j.holder ? 'held' : 'free',
      holder: j.holder ?? undefined,
      pr: j.pr ?? undefined,
      branch: j.branch ?? undefined,
      since: Number.isNaN(since) ? undefined : since,
      queue: Array.isArray(j.queue) ? j.queue.map(queueEntry) : [],
    };
  } catch {
    return { state: 'unknown' };
  }
};
