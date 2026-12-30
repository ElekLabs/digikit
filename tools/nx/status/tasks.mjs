// Tasks for the timeline: completed ones from each lane's Nx task history, running and waiting ones from the samples
// (slot holders and waiter tickets), with the emulator slot wait that came before a run.

// First colon splits the project from the target (targets such as `build:ui` keep theirs).
const targetOf = (id) => id.slice(id.indexOf(':') + 1);

// The colour class of a task: coupled or zero-DSP device, Rust test, Python, TS test, lint/check, build.
// `mode` is the DSP mode seen for a device target in a slot (`zero` or `sharc`).
export const kindOf = (id, mode) => {
  const t = targetOf(id);
  if (t.startsWith('test-device')) return mode === 'sharc' ? 'coupled' : 'device';
  if (/^(rust-tests|test-dsp|test-assembly)/.test(t)) return 'rust';
  if (/^(python|py-|pytest)/.test(t)) return 'python';
  if (/^(test-host|test-wasm|test|vitest)/.test(t)) return 'ts';
  if (
    /^(lint|fmt|rust-fmt|rust-clippy|typecheck|check|layers|device-|runtime-|env-|key-|fixed-|windows-|test-source|vitest-host|project-flow)/.test(
      t,
    )
  )
    return 'lint';
  if (/(build|package|compile|pack|assets)/.test(t)) return 'build';
  return 'other';
};

// The finished tasks of `lanes` ([{ lane, runs }] from readLanes) since `sinceMs`.
export const completedTasks = (lanes, sinceMs, modes = {}) =>
  lanes.flatMap(({ lane, runs }) =>
    runs
      .filter((r) => r.start + r.ms >= sinceMs)
      .map((r) => ({
        lane,
        id: r.id,
        kind: kindOf(r.id, modes[r.id]),
        start: r.start,
        end: r.start + r.ms,
        state: r.code === 0 ? 'done' : 'failed',
        source: 'history',
      })),
  );

const key = (lane, target) => `${lane ?? ''}|${target}`;

// Slot waits and slot runs from a series of samples (time order): which lane waited for which target from when to when,
// and the span each target held a slot. A wait that has not ended has `to` undefined; so has a running span.
export const spansFromSamples = (samples) => {
  const waits = new Map(); // key -> open wait
  const runs = new Map(); // key -> open run span
  const live = new Map(); // key -> open live span (a task seen in the process table)
  const doneWaits = [];
  const doneRuns = [];
  const doneLive = [];
  const modes = {};
  for (const s of samples) {
    const nowWaiting = new Set();
    const nowRunning = new Set();
    const nowLive = new Set();
    for (const t of s.live ?? []) {
      const k = key(t.lane, t.id);
      nowLive.add(k);
      const open = live.get(k);
      if (open) Object.assign(open, { last: s.at, progress: t.progress ?? open.progress });
      else live.set(k, { lane: t.lane, id: t.id, start: s.at - t.ageS * 1000, last: s.at, progress: t.progress });
    }
    for (const [k, t] of live)
      if (!nowLive.has(k)) {
        doneLive.push({ ...t, end: t.last });
        live.delete(k);
      }
    for (const w of s.waiting) {
      if (!w.target) continue;
      const k = key(w.lane, w.target);
      nowWaiting.add(k);
      modes[w.target] = w.mode;
      if (!waits.has(k)) waits.set(k, { lane: w.lane, target: w.target, from: s.at - w.waitedS * 1000, last: s.at });
      else waits.get(k).last = s.at;
    }
    for (const h of s.slots) {
      if (!h.target) continue;
      const k = key(h.lane, h.target);
      nowRunning.add(k);
      modes[h.target] = h.mode;
      const start = s.at - h.ageS * 1000;
      if (!runs.has(k)) runs.set(k, { lane: h.lane, target: h.target, start, last: s.at, mode: h.mode });
      else runs.get(k).last = s.at;
      const w = waits.get(k);
      if (w) {
        doneWaits.push({ lane: w.lane, target: w.target, from: w.from, to: Math.max(w.from, start) });
        waits.delete(k);
      }
    }
    for (const [k, w] of waits)
      if (!nowWaiting.has(k) && !nowRunning.has(k)) {
        doneWaits.push({ lane: w.lane, target: w.target, from: w.from, to: w.last });
        waits.delete(k);
      }
    for (const [k, r] of runs)
      if (!nowRunning.has(k)) {
        doneRuns.push({ ...r, end: r.last });
        runs.delete(k);
      }
  }
  return {
    modes,
    waits: [...doneWaits, ...[...waits.values()].map((w) => ({ lane: w.lane, target: w.target, from: w.from }))],
    runs: [...doneRuns, ...[...runs.values()].map((r) => ({ ...r }))],
    live: [...doneLive, ...[...live.values()].map((t) => ({ ...t }))],
  };
};

const TOLERANCE_MS = 15_000;

// Timeline tasks: history tasks with the wait before them, plus the slot spans the history has not recorded yet
// (running now, or in a run that has not ended: Nx writes its history when the run ends).
export const mergeTasks = ({ completed, spans, now }) => {
  const waitOf = (lane, id, start, end) =>
    spans.waits.find((w) => w.lane === lane && w.target === id && w.from >= start - TOLERANCE_MS && w.from <= end);
  const tasks = completed.map((t) => {
    const w = waitOf(t.lane, t.id, t.start, t.end);
    return w ? { ...t, waitMs: Math.min((w.to ?? now) - w.from, t.end - t.start) } : t;
  });
  const known = (lane, id, start, end) =>
    completed.some(
      (t) => t.lane === lane && t.id === id && t.start <= end + TOLERANCE_MS && t.end >= start - TOLERANCE_MS,
    );
  for (const r of spans.runs) {
    const w = spans.waits.find(
      (x) =>
        x.lane === r.lane && x.target === r.target && x.to !== undefined && Math.abs(x.to - r.start) < TOLERANCE_MS,
    );
    const start = w ? w.from : r.start;
    const end = r.end;
    if (known(r.lane, r.target, start, end ?? now)) continue;
    tasks.push({
      lane: r.lane,
      id: r.target,
      kind: kindOf(r.target, r.mode),
      start,
      end,
      state: end === undefined ? 'running' : 'done',
      waitMs: w ? w.to - w.from : 0,
      source: 'slot',
    });
  }
  // Tasks seen in the process table: the progress goes on the slot bar of the same task, a task without a slot (a Rust
  // test, lint, a build) gets a bar of its own until Nx writes its history.
  const overlaps = (a, b) => a.start <= (b.end ?? now) + TOLERANCE_MS && (a.end ?? now) >= b.start - TOLERANCE_MS;
  for (const l of spans.live ?? []) {
    const same = (t) => t.lane === l.lane && t.id === l.id && t.end === l.end;
    const slotBar = tasks.find((t) => t.source === 'slot' && t.lane === l.lane && t.id === l.id && overlaps(t, l));
    if (slotBar) {
      if (l.progress && slotBar.state === 'running') slotBar.progress = l.progress;
      continue;
    }
    const waitingNow =
      l.end === undefined && spans.waits.some((w) => w.lane === l.lane && w.target === l.id && w.to === undefined);
    if (waitingNow || known(l.lane, l.id, l.start, l.end ?? now) || tasks.some(same)) continue;
    tasks.push({
      lane: l.lane,
      id: l.id,
      kind: kindOf(l.id, spans.modes[l.id]),
      start: l.start,
      end: l.end,
      state: l.end === undefined ? 'running' : 'done',
      waitMs: 0,
      source: 'live',
      ...(l.progress && l.end === undefined ? { progress: l.progress } : {}),
    });
  }
  for (const w of spans.waits)
    if (
      w.to === undefined &&
      !spans.runs.some((r) => r.lane === w.lane && r.target === w.target && r.end === undefined)
    )
      tasks.push({
        lane: w.lane,
        id: w.target,
        kind: kindOf(w.target, spans.modes[w.target]),
        start: w.from,
        end: undefined,
        state: 'waiting',
        waitMs: now - w.from,
        source: 'slot',
      });
  return tasks.filter((t) => t.start !== undefined).toSorted((a, b) => a.start - b.start);
};

// Launcher runs from the samples: Nx writes its task history when a run ends, so a run in progress has no task bars yet.
// Its span still starts when the process started (the sample knows the age), which backfills the time before the
// server started. `tasks` is the count of finished tasks in its log at the last sample.
export const runSpans = (samples) => {
  const byPid = new Map();
  for (const s of samples)
    for (const r of s.runs ?? []) {
      const seen = byPid.get(r.pid);
      byPid.set(r.pid, {
        pid: r.pid,
        lane: r.lane ?? seen?.lane,
        command: r.command,
        start: seen?.start ?? s.at - r.ageS * 1000,
        last: s.at,
        tasks: r.tasks,
      });
    }
  const lastAt = samples.at(-1)?.at;
  return [...byPid.values()].map(({ last, ...r }) => ({ ...r, end: last === lastAt ? undefined : last }));
};
