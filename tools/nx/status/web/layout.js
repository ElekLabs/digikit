// Pure layout logic of the page (no DOM): sub-row packing of overlapping bars, the stacked CPU series and the time
// scale. The page (app.js) draws what these return; tests run them under node.

export const KINDS = [
  ['coupled', 'coupled device'],
  ['device', 'zero-DSP device'],
  ['rust', 'Rust test'],
  ['python', 'Python'],
  ['ts', 'TS test'],
  ['lint', 'lint / check'],
  ['build', 'build'],
  ['other', 'other'],
];

// Greedy interval packing: each task gets the first sub-row whose last bar ended before it starts. Returns the tasks
// with `row` and the number of rows. `now` closes open tasks.
export const packRows = (tasks, now, gapMs = 1000) => {
  const ends = [];
  const placed = [...tasks]
    .toSorted((a, b) => a.start - b.start)
    .map((t) => {
      let row = ends.findIndex((end) => end + gapMs <= t.start);
      if (row < 0) row = ends.length;
      ends[row] = t.end ?? now;
      return { ...t, row };
    });
  return { tasks: placed, rows: Math.max(1, ends.length) };
};

// x position of a time in [from, to] on a line of `width` pixels from `left`.
export const timeScale = (from, to, left, width) => (t) =>
  left + ((Math.min(Math.max(t, from), to) - from) / (to - from)) * width;

// Stacked areas of cores per lane: `layers` is [{ lane, points: [{ x: time, y0, y1 }] }] with lanes ordered by total use
// (largest at the bottom). Lanes with no use in the window are left out.
export const stackSeries = (samples) => {
  const totals = new Map();
  for (const s of samples)
    for (const [lane, v] of Object.entries(s.laneCpu)) totals.set(lane, (totals.get(lane) ?? 0) + v);
  const lanes = [...totals]
    .filter(([, v]) => v > 0.01)
    .toSorted((a, b) => b[1] - a[1])
    .map(([lane]) => lane);
  const base = samples.map(() => 0);
  return lanes.map((lane) => ({
    lane,
    points: samples.map((s, i) => {
      const y0 = base[i];
      base[i] += s.laneCpu[lane] ?? 0;
      return { x: s.at, y0, y1: base[i] };
    }),
  }));
};

// Tick times every `stepMin` minutes (aligned to the local clock) inside [from, to].
export const ticks = (from, to, stepMin) => {
  const step = stepMin * 60_000;
  const offset = new Date(from).getTimezoneOffset() * 60_000;
  const first = Math.ceil((from - offset) / step) * step + offset;
  const out = [];
  for (let t = first; t <= to; t += step) out.push(t);
  return out;
};

export const duration = (s) => {
  const t = Math.round(s);
  if (t >= 3600) return `${Math.floor(t / 3600)}h${String(Math.floor((t % 3600) / 60)).padStart(2, '0')}m`;
  if (t >= 60) return `${Math.floor(t / 60)}m${String(t % 60).padStart(2, '0')}s`;
  return `${t}s`;
};

// Lanes of the history that have something to show, busiest first, the main checkout's order otherwise.
export const visibleLanes = (lanes, tasks, runs = []) => {
  const count = new Map();
  for (const t of [...tasks, ...runs]) count.set(t.lane ?? '', (count.get(t.lane ?? '') ?? 0) + 1);
  return lanes
    .filter((l) => l.sessions.length > 0 || count.has(l.lane))
    .toSorted((a, b) => (count.get(b.lane) ?? 0) - (count.get(a.lane) ?? 0));
};

// Slot progress: fraction of the last passing duration, capped at 1, and whether it is over (1.5 times, as the report).
export const slotProgress = (slot) =>
  slot.lastPassS ? { fraction: Math.min(1, slot.ageS / slot.lastPassS), known: true } : { fraction: 0, known: false };

// ---- smoothing, lane order and colours

// Trailing mean of `values` (parallel to `times`) over the last `windowMs`.
export const rollingMean = (times, values, windowMs) => {
  const out = [];
  let lo = 0;
  let sum = 0;
  for (let i = 0; i < times.length; i += 1) {
    sum += values[i];
    while (times[i] - times[lo] > windowMs) {
      sum -= values[lo];
      lo += 1;
    }
    out.push(sum / (i - lo + 1));
  }
  return out;
};

// Samples with `laneCpu` and the emulator `actual` smoothed over `windowMs` (the raw samples stay for the readout).
export const smoothSamples = (samples, windowMs = 10_000) => {
  const times = samples.map((s) => s.at);
  const lanes = new Set(samples.flatMap((s) => Object.keys(s.laneCpu)));
  const byLane = new Map(
    [...lanes].map((l) => [
      l,
      rollingMean(
        times,
        samples.map((s) => s.laneCpu[l] ?? 0),
        windowMs,
      ),
    ]),
  );
  const actual = rollingMean(
    times,
    samples.map((s) => s.emu.actual),
    windowMs,
  );
  return samples.map((s, i) => ({
    ...s,
    laneCpu: Object.fromEntries([...byLane].map(([l, v]) => [l, v[i]])),
    emu: { ...s.emu, actual: actual[i] },
  }));
};

// The "other" CPU ('' in laneCpu) split into the `count` commands that used most over these samples plus the rest, as
// pseudo-lanes keyed `~name` and `~rest`. The samples carry each sample's biggest commands (`otherTop`); a command
// outside a sample's list counts for the rest. Returns { samples, keys }; without any command names it changes nothing.
export const OTHER_PREFIX = '~';
export const splitOther = (samples, count = 3) => {
  const totals = new Map();
  for (const s of samples) for (const t of s.otherTop ?? []) totals.set(t.name, (totals.get(t.name) ?? 0) + t.cores);
  const names = [...totals]
    .toSorted((a, b) => b[1] - a[1])
    .slice(0, count)
    .map(([name]) => name);
  if (names.length === 0) return { samples, keys: [] };
  const keys = [...names.map((n) => `${OTHER_PREFIX}${n}`), `${OTHER_PREFIX}rest`];
  return {
    keys,
    samples: samples.map((s) => {
      const { '': other = 0, ...lanes } = s.laneCpu;
      const own = Object.fromEntries(
        names.map((n) => [`${OTHER_PREFIX}${n}`, (s.otherTop ?? []).find((t) => t.name === n)?.cores ?? 0]),
      );
      const used = Object.values(own).reduce((a, b) => a + b, 0);
      return { ...s, laneCpu: { ...lanes, ...own, [`${OTHER_PREFIX}rest`]: Math.max(0, other - used) } };
    }),
  };
};

// Stable lane order: the non-repo processes ('') first (the bottom of a stack), then the lanes by name. It does not
// depend on use, so a lane keeps its place and its colour from one redraw to the next.
export const laneOrder = (lanes) => ['', ...[...new Set(lanes)].filter((l) => l).toSorted()];

// Colour index of a lane: its place among the named lanes (the '' lane has none: it is always grey).
export const laneColorIndex = (order, lane) => (lane === '' ? -1 : order.indexOf(lane) - 1);

// Stacked areas in the stable order (see stackSeries); lanes without use in the window are left out.
export const stackStable = (samples, order) => {
  const used = new Set();
  for (const s of samples) for (const [lane, v] of Object.entries(s.laneCpu)) if (v > 0.01) used.add(lane);
  const base = samples.map(() => 0);
  return order
    .filter((lane) => used.has(lane))
    .map((lane) => ({
      lane,
      points: samples.map((s, i) => {
        const y0 = base[i];
        base[i] += s.laneCpu[lane] ?? 0;
        return { x: s.at, y0, y1: base[i] };
      }),
    }));
};

// Label y positions without overlap: sorted by `want`, pushed apart by `gap`, kept inside [lo, hi].
export const spreadLabels = (wants, gap, lo, hi) => {
  const idx = wants.map((w, i) => [w, i]).toSorted((a, b) => a[0] - b[0]);
  const ys = idx.map(([w]) => Math.min(Math.max(w, lo), hi));
  for (let i = 1; i < ys.length; i += 1) ys[i] = Math.max(ys[i], ys[i - 1] + gap);
  if (ys.length && ys.at(-1) > hi) {
    ys[ys.length - 1] = hi;
    for (let i = ys.length - 2; i >= 0; i -= 1) ys[i] = Math.min(ys[i], ys[i + 1] - gap);
  }
  const out = [];
  idx.forEach(([, i], k) => {
    out[i] = ys[k];
  });
  return out;
};

// ---- timeline rows

// The target of a task id (`project:target`), short for a bar label.
export const shortTarget = (id) => id.slice(id.indexOf(':') + 1).replace(/^test-device--/, '');

// Sort keys of the timeline: label and the metric each compares (see `compareTasks`).
export const SORT_KEYS = [
  ['state', 'state (running, waiting, done)'],
  ['wait', 'longest waiting'],
  ['run', 'longest running'],
  ['over', 'most over last pass'],
  ['start', 'start time'],
];

// Slot wait so far (waiting) or in total (finished or running), ms.
export const waitedMs = (t, now) => (t.state === 'waiting' ? now - t.start : (t.waitMs ?? 0));
// Time in a slot, ms: zero while waiting, else from the end of the wait to the end (or now).
export const ranMs = (t, now) => (t.state === 'waiting' ? 0 : Math.max(0, (t.end ?? now) - t.start - (t.waitMs ?? 0)));
// Run time over the last passing duration of the target (age while running, duration when finished); undefined when
// the target has no earlier pass.
export const overRatio = (t, now, lastPass) => {
  const last = lastPass?.get(t.id);
  return t.state === 'waiting' || !last ? undefined : ranMs(t, now) / 1000 / last;
};
const STATE_RANK = { running: 0, waiting: 1, done: 2, failed: 2 };

// Comparator of tasks for a sort key and direction ('asc' or 'desc'). The state key ascends running, waiting, done;
// the others ascend from the smallest value, so descending puts the longest first. A task without a value (no earlier
// pass for `over`) goes last in either direction; ties fall back to the start time, then the id.
export const compareTasks = (key, dir, { now, lastPass }) => {
  const sign = dir === 'desc' ? -1 : 1;
  const value = {
    state: (t) => STATE_RANK[t.state] ?? 2,
    wait: (t) => waitedMs(t, now),
    run: (t) => ranMs(t, now),
    over: (t) => overRatio(t, now, lastPass),
    start: (t) => t.start,
  }[key];
  return (a, b) => {
    const x = value(a);
    const y = value(b);
    if (x === undefined || y === undefined) {
      if (x !== y) return x === undefined ? 1 : -1;
    } else if (x !== y) return sign * (x - y);
    return sign * (a.start - b.start) || a.id.localeCompare(b.id);
  };
};

// Rows of one lane. By state (the default): running rows, one collapsed queue row (count, longest wait, since when,
// or the waiting tasks as rows when `expanded`), then the finished tasks; overlapping bars of a group share a row and
// a descending direction reverses the groups. By another key: one task per row in sorted order, the collapsed queue
// row first and its tasks left out, expanded the waiting tasks sorted among the others. Each row: { kind, tasks[] }
// plus `queue` for the collapsed one.
export const laneRows = (tasks, now, expanded = false, { key = 'state', dir = 'asc', lastPass } = {}) => {
  const compare = compareTasks(key, dir, { now, lastPass });
  const waiting = tasks.filter((t) => t.state === 'waiting');
  const queue = waiting.length
    ? {
        kind: 'queue',
        tasks: waiting,
        queue: {
          count: waiting.length,
          since: Math.min(...waiting.map((t) => t.start)),
          longestMs: Math.max(...waiting.map((t) => now - t.start)),
        },
      }
    : undefined;
  if (key !== 'state') {
    const list = tasks.filter((t) => expanded || t.state !== 'waiting').toSorted(compare);
    const kind = (t) => (t.state === 'running' ? 'running' : t.state === 'waiting' ? 'waiting' : 'done');
    return [...(queue && !expanded ? [queue] : []), ...list.map((t) => ({ kind: kind(t), tasks: [t] }))];
  }
  const groups = [];
  const pack = (list, kind) => {
    const p = packRows(list, now);
    const rows = [];
    for (let r = 0; r < p.rows; r += 1) rows.push({ kind, tasks: p.tasks.filter((t) => t.row === r) });
    groups.push(rows);
  };
  const running = tasks.filter((t) => t.state === 'running');
  const finished = tasks.filter((t) => t.state !== 'running' && t.state !== 'waiting');
  if (running.length) pack(running, 'running');
  if (waiting.length) {
    if (expanded) pack(waiting, 'waiting');
    else groups.push([queue]);
  }
  if (finished.length) pack(finished, 'done');
  return (dir === 'desc' ? groups.reverse() : groups).flat();
};

// ---- lane drill-down

// Last passing duration (s) per task id: the slots' own record first, then the latest finished task of the history.
export const lastPassMap = (tasks, slots = []) => {
  const map = new Map();
  for (const t of [...tasks].toSorted((a, b) => a.start - b.start))
    if (t.state === 'done' && t.end !== undefined) map.set(t.id, (t.end - t.start - (t.waitMs ?? 0)) / 1000);
  for (const s of slots) if (s.target && s.lastPassS) map.set(s.target, s.lastPassS);
  return map;
};

// Progress of a lane's tasks in the window and an estimated finish: the remaining time of the running tasks (last pass
// minus age) and the last pass of each waiting one, spread over the running tasks. `unknown` counts tasks with no pass.
export const laneProgress = (tasks, now, lastPass) => {
  const count = (state) => tasks.filter((t) => t.state === state).length;
  const running = tasks.filter((t) => t.state === 'running');
  const waiting = tasks.filter((t) => t.state === 'waiting');
  let remainingS = 0;
  let unknown = 0;
  for (const t of running) {
    const last = lastPass.get(t.id);
    if (last === undefined) unknown += 1;
    else remainingS += Math.max(0, last - (now - t.start - (t.waitMs ?? 0)) / 1000);
  }
  for (const t of waiting) {
    const last = lastPass.get(t.id);
    if (last === undefined) unknown += 1;
    else remainingS += last;
  }
  const open = running.length + waiting.length;
  const known = open - unknown;
  return {
    done: tasks.filter((t) => t.state === 'done' || t.state === 'failed').length,
    failed: count('failed'),
    running: running.length,
    waiting: waiting.length,
    total: tasks.length,
    unknown,
    etaMs: open === 0 || known === 0 ? undefined : now + (remainingS / Math.max(1, running.length)) * 1000,
  };
};

// The `count` longest tasks (finished or still open) of a lane.
export const longestTasks = (tasks, now, count = 5) =>
  [...tasks]
    .map((t) => ({ ...t, ms: (t.end ?? now) - t.start }))
    .toSorted((a, b) => b.ms - a.ms)
    .slice(0, count);

// ---- crosshair

// The values at time `t`: the nearest sample's cores per lane, emulator cores and waiters per reason class, and the
// number of tasks running at that instant (from the tasks' start and end).
export const valuesAt = (samples, tasks, t, now, classify) => {
  if (samples.length === 0) return undefined;
  let best = samples[0];
  for (const s of samples) if (Math.abs(s.at - t) < Math.abs(best.at - t)) best = s;
  const waiters = { budget: 0, machine: 0, queue: 0, other: 0 };
  for (const w of best.waiting) waiters[classify(w.reason).cls] += 1;
  return {
    at: best.at,
    laneCpu: best.laneCpu,
    cores: best.cores,
    busy: best.busy,
    emu: best.emu,
    waiters,
    running: tasks.filter(
      (x) => x.state !== 'waiting' && x.start + (x.waitMs ?? 0) <= best.at && (x.end ?? now) >= best.at,
    ).length,
  };
};

// ---- time windows

export const WINDOWS = [5, 15, 30, 60, 120, 240]; // minutes the selector can offer

// Window options the history holds: those up to the first one longer than the buffered span (so 2 h shows up once more
// than an hour is buffered, 4 h once more than two).
export const windowOptions = (spanMs) => {
  const options = WINDOWS.filter((m) => m <= 60);
  for (const m of WINDOWS.filter((w) => w > 60)) {
    const prev = WINDOWS[WINDOWS.indexOf(m) - 1];
    if (spanMs > prev * 60_000) options.push(m);
    else break;
  }
  return options;
};

// Tick spacing (minutes) of the shared time axis for a window.
export const tickStep = (minutes) =>
  [
    [5, 1],
    [15, 2],
    [30, 5],
    [60, 10],
    [120, 20],
    [240, 30],
  ].find(([m]) => minutes <= m)?.[1] ?? 60;

// Rolling-mean width for the CPU series: about 5 s at 5 min, 10 s at 30 min, 60 s at 4 h (linear between the points).
export const smoothWindowMs = (minutes) => {
  const pts = [
    [5, 5],
    [30, 10],
    [240, 60],
  ];
  if (minutes <= pts[0][0]) return pts[0][1] * 1000;
  for (let i = 1; i < pts.length; i += 1) {
    const [m0, s0] = pts[i - 1];
    const [m1, s1] = pts[i];
    if (minutes <= m1) return (s0 + ((minutes - m0) / (m1 - m0)) * (s1 - s0)) * 1000;
  }
  return pts.at(-1)[1] * 1000;
};

// "test k of n: name, 12s" for a running device task (progress from the reporter's records), else undefined.
export const progressLabel = (progress, now) => {
  if (!progress) return undefined;
  const name = progress.name ? `: ${progress.name}` : '';
  const since = progress.since ? `, ${duration(Math.max(0, now - progress.since) / 1000)}` : '';
  return `test ${progress.k} of ${progress.n}${name}${since}`;
};
