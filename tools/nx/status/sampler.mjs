// The sampler: every tick takes a snapshot (cheap collectors), reduces it to a sample, runs the alert rules, keeps the
// last WINDOW_MS in memory and appends to the sample store. Task history (databases of every worktree) is read at most
// every HEAVY_MS. `collect(heavy)` gives a snapshot and the context around it (lsof runs only when `heavy`).
import { clusters } from '../gate-history/lanes.mjs';
import { AlertState } from './alerts.mjs';
import { toSample } from './sample.mjs';
import { completedTasks, mergeTasks, runSpans, spansFromSamples } from './tasks.mjs';

export const TICK_MS = 2000;
export const HEAVY_MS = 10_000;
export const WINDOW_MS = 4 * 3600_000;
export const MAX_MINUTES = WINDOW_MS / 60_000;
const MAX_POINTS = 1500; // samples a history window sends at most (older stretches are thinned)
export const HISTORY_READ_MS = 6 * 3600_000; // gate runs and tasks are read this far back

export class Sampler {
  #buffer = [];
  #listeners = new Set();
  #alerts = new AlertState();
  #heavyAt = -Infinity;
  #lanes = [];
  #context = { mergeSlot: { state: 'unknown' }, worktrees: [] };
  #last;
  #opts;

  // opts: collect(heavy) -> { snapshot, mergeSlot, worktrees }; readLanes(worktrees, sinceMs); store; now.
  constructor(opts) {
    this.#opts = { now: Date.now, ...opts };
  }

  // Reload stored samples (and replay them through the alert state so the tail timers continue).
  restore() {
    const now = this.#opts.now();
    for (const s of this.#opts.store?.load(now - WINDOW_MS) ?? []) {
      this.#alerts.observe(s);
      this.#buffer.push(s);
    }
  }

  async tick() {
    const now = this.#opts.now();
    const heavy = now - this.#heavyAt >= HEAVY_MS;
    const { snapshot, mergeSlot, worktrees, branches } = await this.#opts.collect(heavy);
    if (heavy) {
      this.#heavyAt = now;
      this.#context = { mergeSlot, worktrees, branches: branches ?? this.#context.branches };
      try {
        this.#lanes = this.#opts.readLanes(worktrees, now - HISTORY_READ_MS);
      } catch {
        this.#lanes = [];
      }
    } else this.#context = { ...this.#context, mergeSlot };
    const sample = toSample(snapshot);
    sample.alerts = this.#alerts.observe(sample);
    this.#buffer.push(sample);
    const cut = sample.at - WINDOW_MS;
    while (this.#buffer.length > 0 && this.#buffer[0].at < cut) this.#buffer.shift();
    this.#last = { snapshot, sample };
    this.#opts.store?.append(sample);
    for (const listener of this.#listeners) listener(sample);
    return sample;
  }

  subscribe(listener) {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  latest() {
    return (
      this.#last && { ...this.#last.snapshot, laneCpu: this.#last.sample.laneCpu, mergeSlot: this.#context.mergeSlot }
    );
  }

  // The window the page draws: samples, tasks (history merged with slot spans), lanes with sessions, merge slot, gate runs.
  history(minutes = 30) {
    const now = this.#opts.now();
    const since = now - Math.min(minutes, MAX_MINUTES) * 60_000;
    const inWindow = this.#buffer.filter((s) => s.at >= since);
    const samples = thin(inWindow, MAX_POINTS);
    const spans = spansFromSamples(this.#buffer);
    const completed = completedTasks(this.#lanes, since, spans.modes);
    const tasks = mergeTasks({ completed, spans, now }).filter((t) => (t.end ?? now) >= since);
    const detail = new Map((this.#last?.snapshot.sessions ?? []).map((c) => [c.pid, c]));
    const lanes = new Map();
    const last = this.#buffer.at(-1);
    for (const s of last?.sessions ?? [])
      for (const key of s.lanes?.length ? s.lanes : [s.lane ?? ''])
        lanes.set(key, [...(lanes.get(key) ?? []), { pid: s.pid, ageS: s.ageS }]);
    for (const t of tasks) if (!lanes.has(t.lane ?? '')) lanes.set(t.lane ?? '', []);
    for (const r of runSpans(this.#buffer)) if (r.lane && !lanes.has(r.lane)) lanes.set(r.lane, []);
    for (const s of samples) for (const l of Object.keys(s.laneCpu)) if (l && !lanes.has(l)) lanes.set(l, []);
    return {
      now,
      minutes,
      oldest: this.#buffer[0]?.at,
      samples,
      tasks,
      runs: runSpans(this.#buffer).filter((r) => (r.end ?? now) >= since),
      lanes: [...lanes].map(([lane, sessions]) => ({
        lane,
        name: lane ? lane.split('/').pop() : 'other',
        branch: lane ? this.#context.branches?.[lane] : undefined,
        sessions: sessions.map((c) => ({ ...c, title: detail.get(c.pid)?.title, name: detail.get(c.pid)?.name })),
      })),
      sessions: this.#last?.snapshot.sessions ?? [],
      top: this.#last?.snapshot.top ?? [],
      mergeSlot: this.#context.mergeSlot,
      gate: recentGate(this.#lanes),
    };
  }
}

// The newest run clusters of every lane that took at least two tasks: wall, parallelism and the tail.
export const recentGate = (lanes, count = 8) =>
  lanes
    .flatMap(({ lane, runs }) => clusters(runs).map((c) => ({ lane, ...c })))
    .filter((c) => c.tasks.length >= 2 && c.wall <= 2 * 3600_000)
    .toSorted((a, b) => b.end - a.end)
    .slice(0, count)
    .map((c) => ({
      lane: c.lane,
      start: c.start,
      end: c.end,
      wall: c.wall,
      parallelism: c.parallelism,
      tasks: c.tasks.length,
      failed: c.tasks.filter((t) => t.code !== 0).length,
      tailMs: c.tailMs,
      tailTasks: c.tailTasks.slice(0, 3),
    }));

// At most about `max` samples, evenly thinned, the newest always kept.
export const thin = (samples, max) => {
  if (samples.length <= max) return samples;
  const k = Math.ceil(samples.length / max);
  return samples.filter((_, i) => (samples.length - 1 - i) % k === 0);
};
