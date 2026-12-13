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

/** The wall clock of a run as a share of its task time, when no history says otherwise (the median of the local histories measured 2026-12-13: 0.1 to 0.45). */
export const DEFAULT_WALL_SHARE = 0.35;
const GAP_MS = 10 * 60 * 1000;
const GATE_MIN_TASKS = 30;
const GATE_MIN_MS = 30 * 60 * 1000;
const MIN_GATES = 3;

/**
 * The calibration of the estimate from real gate runs: the median of wall time / sum of task times over the past runs of gate size.
 * A run is a chain of executed tasks with no gap over 10 minutes between one end and the next start; a gate-sized run has at least
 * 30 tasks and 30 minutes of task time. The perfect-slots schedule (`wallClock`) ran 3 to 6 times short of these: tasks wait on
 * each other, on builds and on the other sessions. With fewer than 3 such runs the default share applies.
 */
export const wallShare = (runs) => {
  const rows = runs.filter((r) => r.status === 'success' && r.ms > 0).sort((a, b) => a.start - b.start);
  const shares = [];
  const close = (chain, first, last) => {
    const sum = chain.reduce((a, r) => a + r.ms, 0);
    if (chain.length >= GATE_MIN_TASKS && sum >= GATE_MIN_MS) shares.push((last - first) / sum);
  };
  let chain = [];
  let first = 0;
  let last = 0;
  for (const r of rows) {
    if (chain.length && r.start - last > GAP_MS) {
      close(chain, first, last);
      chain = [];
    }
    if (!chain.length) first = r.start;
    chain.push(r);
    last = chain.length === 1 ? r.start + r.ms : Math.max(last, r.start + r.ms);
  }
  if (chain.length) close(chain, first, last);
  if (shares.length < MIN_GATES) return DEFAULT_WALL_SHARE;
  return median(shares);
};

/** The expected wall clock in ms: the calibrated share of the task time, never below the perfect schedule on `slots` slots. */
export const expectedWall = (durations, slots, share = DEFAULT_WALL_SHARE) =>
  Math.max(
    wallClock(durations, slots),
    share * durations.reduce((a, d) => a + d, 0),
  );

/** The report lines for `ids` against the history `med` on `slots` slots; `share` is `wallShare` of the past runs. */
export const estimateLines = (ids, med, slots, share = DEFAULT_WALL_SHARE) => {
  const known = ids.filter((id) => med[id] !== undefined);
  const unknown = ids.filter((id) => med[id] === undefined);
  const min = (ms) => `${(ms / 60000).toFixed(1)} min`;
  const durations = known.map((id) => med[id]);
  const sum = durations.reduce((a, d) => a + d, 0);
  return [
    `test:subset: estimate: ${known.length} of ${ids.length} tasks with history, task time ${min(sum)}, expected wall time ${min(
      expectedWall(durations, slots, share),
    )} (${(share * 100).toFixed(0)}% of task time from past gate runs; ${min(wallClock(durations, slots))} if ${slots} slots stayed full; median of past runs, a cache hit costs seconds)`,
    ...(unknown.length ? [`  unknown (no history): ${unknown.join(' ')}`] : []),
  ];
};
