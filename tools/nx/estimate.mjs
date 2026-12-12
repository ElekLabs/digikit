// The time estimate of a selection (`test-subset --gate --explain`): each selected device task's median past duration from Nx's local task
// history, and the wall clock of running them on `slots` emulator slots. Read-only; a task with no history is listed as unknown. Pure.

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};

/** `{ id: median ms }` of the executed (success) runs per `project:target` id; `runs`: readRunsFrom rows. */
export const medians = (runs) => {
  const by = new Map();
  for (const r of runs) if (r.status === 'success' && r.ms > 0) by.set(r.id, [...(by.get(r.id) ?? []), r.ms]);
  return Object.fromEntries([...by].map(([id, ms]) => [id, median(ms)]));
};

/** Wall clock in ms of `durations` started longest first on `slots` slots (a greedy schedule). */
export const wallClock = (durations, slots) => {
  const free = Array.from({ length: Math.max(1, slots) }, () => 0);
  for (const d of [...durations].sort((a, b) => b - a)) {
    const i = free.indexOf(Math.min(...free));
    free[i] += d;
  }
  return Math.max(0, ...free);
};

/** The report lines for `ids` against the history `med` on `slots` slots. */
export const estimateLines = (ids, med, slots) => {
  const known = ids.filter((id) => med[id] !== undefined);
  const unknown = ids.filter((id) => med[id] === undefined);
  const min = (ms) => `${(ms / 60000).toFixed(1)} min`;
  const sum = known.reduce((a, id) => a + med[id], 0);
  return [
    `test:subset: estimate: ${known.length} of ${ids.length} tasks with history, ${min(sum)} of task time, about ${min(
      wallClock(
        known.map((id) => med[id]),
        slots,
      ),
    )} on ${slots} slots (median of past runs; a cache hit costs seconds)`,
    ...(unknown.length ? [`  unknown (no history): ${unknown.join(' ')}`] : []),
  ];
};
