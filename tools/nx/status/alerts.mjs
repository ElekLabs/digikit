// Alert rules over samples. Pure, apart from the state that remembers how long a lane has had one task running alone
// (`observe` is called with each sample in time order; replaying stored samples rebuilds the state).
export const IDLE_WAITER_CORES = 4;
export const BUDGET_USE_MIN = 0.6;
export const ALONE_S = 180;
export const ORPHAN_CPU = 20;
export const OVERUSE_FACTOR = 1.5; // a holder using this many times its budgeted cores
export const BUILD_HELD_S = 60; // a holder under BUILD_IDLE_CPU while a build runs below it for this long
export const BUILD_IDLE_CPU = 5;
export const OUTSIDE_CORES = 2; // a process group outside every lane using this many cores ...
export const OUTSIDE_S = 60; // ... for this long
export const INDEXER_CORES = 1; // Spotlight indexers above this many cores
const BUDGET = /> budget \d+/;
const INDEXER = /^(mds_stores|mdworker)/;
const BUSY = /machine busy|idle [\d.]+ < [\d.]+/;

const laneName = (lane) => (lane ? lane.split('/').pop() : '?');

export class AlertState {
  #alone = new Map(); // lane -> { since, target }
  #building = new Map(); // holder pid -> since
  #outside = new Map(); // command name -> since it first used OUTSIDE_CORES in a row

  observe(sample) {
    const out = [];
    const { waiting, slots, runs, emu } = sample;
    if (waiting.length > 0 && sample.idle >= IDLE_WAITER_CORES)
      out.push({
        id: 'waiters-idle',
        level: 'warn',
        text: `${waiting.length} waiting while ${sample.idle.toFixed(1)} cores are idle: ${waiting[0].reason ?? 'no decision yet'}`,
      });
    const byBudget = waiting.filter((w) => BUDGET.test(w.reason ?? ''));
    if (byBudget.length > 0 && emu.actual < BUDGET_USE_MIN * emu.budget)
      out.push({
        id: 'budget-underused',
        level: 'warn',
        text: `budget full (${emu.budgeted} of ${emu.budget} cores budgeted) but the emulators use ${emu.actual.toFixed(1)} cores (${Math.round((100 * emu.actual) / emu.budget)}%)`,
      });
    out.push(...this.#tail(sample.at, { waiting, slots, runs }));
    out.push(...this.#holders(sample.at, slots));
    out.push(...this.#outsideLoad(sample));
    const where = new Map();
    for (const s of slots) if (s.target) where.set(s.target, [...(where.get(s.target) ?? []), s.lane]);
    for (const [target, lanes] of where)
      if (new Set(lanes).size > 1)
        out.push({
          id: 'duplicate-target',
          level: 'warn',
          text: `${target} runs in ${[...new Set(lanes)].map(laneName).join(' and ')} at the same time`,
        });
    for (const o of sample.orphans ?? [])
      out.push({
        id: 'orphan-emulator',
        level: 'bad',
        text: `orphan digi-emud pid ${o.pid} (PPID 1) uses ${o.cpu.toFixed(0)}% CPU`,
      });
    return out;
  }

  // A group of processes outside every lane using 2 cores for over a minute (the machine looks busy to the gate), and the
  // Spotlight indexers above one core. The detail names the process to look for: pid, parent and terminal.
  #outsideLoad(sample) {
    const out = [];
    const seen = new Set();
    const busy = sample.waiting.some((w) => BUSY.test(w.reason ?? ''));
    for (const r of sample.outside ?? []) {
      const detail = {
        name: r.name,
        count: r.count,
        cores: r.cores,
        pid: r.pid,
        parent: r.parent,
        tty: r.tty,
        scope: r.scope,
      };
      const label = `${r.name}${r.count > 1 ? ` ×${r.count}` : ''}`;
      if (INDEXER.test(r.name)) {
        if (r.cores > INDEXER_CORES)
          out.push({
            id: 'system-indexer',
            level: 'warn',
            text: `${label} (Spotlight indexing) uses ${r.cores.toFixed(1)} cores`,
            detail,
          });
        continue;
      }
      if (r.cores < OUTSIDE_CORES) continue;
      seen.add(r.name);
      const since = this.#outside.get(r.name) ?? sample.at;
      this.#outside.set(r.name, since);
      if (sample.at - since > OUTSIDE_S * 1000)
        out.push({
          id: 'outside-cpu',
          level: 'warn',
          text: `${label} uses ${r.cores.toFixed(1)} cores outside any lane${busy ? '; gate tasks wait on machine busy' : ''}`,
          detail,
        });
    }
    for (const name of this.#outside.keys()) if (!seen.has(name)) this.#outside.delete(name);
    return out;
  }

  // A holder using 1.5 times its budget or more, and a holder idle for a minute while a cargo/rustc below it works.
  #holders(at, slots) {
    const out = [];
    const seen = new Set();
    for (const s of slots) {
      const used = s.cpu / 100;
      const name = s.target ?? `pid ${s.pid}`;
      if (used >= OVERUSE_FACTOR * s.cores)
        out.push({
          id: 'slot-overuse',
          level: 'warn',
          text: `${name} uses ${used.toFixed(1)} cores on a ${s.cores}-core budget`,
        });
      const build = s.kinds?.cargo;
      const idle = s.cpu - (build?.cpu ?? 0) < BUILD_IDLE_CPU;
      if (build && idle) {
        seen.add(s.pid);
        const since = this.#building.get(s.pid) ?? at;
        this.#building.set(s.pid, since);
        if (at - since > BUILD_HELD_S * 1000)
          out.push({
            id: 'slot-held-during-build',
            level: 'warn',
            text: `${name} holds a slot while cargo/rustc builds below it (${Math.round((at - since) / 1000)} s, no other CPU)`,
          });
      }
    }
    for (const pid of this.#building.keys()) if (!seen.has(pid)) this.#building.delete(pid);
    return out;
  }

  // A lane whose run has finished some tasks, has no waiter and exactly one task in a slot is at its tail.
  #tail(at, { waiting, slots, runs }) {
    const out = [];
    const seen = new Set();
    for (const run of runs) {
      const lane = run.lane;
      if (!lane || seen.has(lane)) continue;
      seen.add(lane);
      const mine = slots.filter((s) => s.lane === lane);
      const done = (run.tasks?.ok ?? 0) + (run.tasks?.fail ?? 0);
      const alone = mine.length === 1 && done > 0 && !waiting.some((w) => w.lane === lane);
      const prev = this.#alone.get(lane);
      if (!alone) {
        this.#alone.delete(lane);
        continue;
      }
      const state = prev && prev.target === mine[0].target ? prev : { since: at, target: mine[0].target };
      this.#alone.set(lane, state);
      if (at - state.since > ALONE_S * 1000)
        out.push({
          id: 'tail-alone',
          level: 'warn',
          text: `${state.target ?? 'one task'} has run alone for ${Math.round((at - state.since) / 60000)} min at the tail of a run in ${laneName(lane)}`,
        });
    }
    for (const lane of this.#alone.keys()) if (!seen.has(lane)) this.#alone.delete(lane);
    return out;
  }
}
