// Alert rules over samples. Pure, apart from the state that remembers how long a lane has had one task running alone
// (`observe` is called with each sample in time order; replaying stored samples rebuilds the state).
export const IDLE_WAITER_CORES = 4;
export const BUDGET_USE_MIN = 0.6;
export const ALONE_S = 180;
export const ORPHAN_CPU = 20;
export const OVERUSE_FACTOR = 1.5; // a holder using this many times its budgeted cores
export const BUILD_HELD_S = 60; // a holder under BUILD_IDLE_CPU while a build runs below it for this long
export const BUILD_IDLE_CPU = 5;
const BUDGET = /> budget \d+/;

const laneName = (lane) => (lane ? lane.split('/').pop() : '?');

export class AlertState {
  #alone = new Map(); // lane -> { since, target }
  #building = new Map(); // holder pid -> since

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
    for (const pid of [...this.#building.keys()]) if (!seen.has(pid)) this.#building.delete(pid);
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
    for (const lane of [...this.#alone.keys()]) if (!seen.has(lane)) this.#alone.delete(lane);
    return out;
  }
}
