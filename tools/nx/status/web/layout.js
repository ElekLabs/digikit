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
    .sort((a, b) => a.start - b.start)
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
    .sort((a, b) => b[1] - a[1])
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
    .sort((a, b) => (count.get(b.lane) ?? 0) - (count.get(a.lane) ?? 0));
};

// Slot progress: fraction of the last passing duration, capped at 1, and whether it is over (1.5 times, as the report).
export const slotProgress = (slot) =>
  slot.lastPassS ? { fraction: Math.min(1, slot.ageS / slot.lastPassS), known: true } : { fraction: 0, known: false };
