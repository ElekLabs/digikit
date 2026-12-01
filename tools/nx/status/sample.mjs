// One compact sample of a snapshot: what the timeline, the CPU strip, the slot panel and the alerts read.
export const toSample = (snap) => {
  const m = snap.machine;
  const actual = snap.emulators.reduce((sum, e) => sum + e.cpu / 100, 0);
  return {
    at: snap.at,
    cores: m.cores.total,
    busy: m.busy.overall,
    idle: (m.cores.total * (100 - m.busy.overall)) / 100,
    load: m.load,
    reserve: m.reserve,
    emu: { budgeted: m.emulatorCores.used, actual, budget: m.emulatorCores.budget },
    laneCpu: snap.laneCpu,
    otherTop: snap.otherTop,
    outside: snap.outside,
    slots: snap.emulators.map((e) => ({
      slot: e.slot,
      pid: e.pid,
      lane: e.lane,
      target: e.target,
      mode: e.mode,
      cores: e.cores,
      cpu: e.cpu,
      kinds: e.kinds,
      ageS: e.ageS,
      lastPassS: e.lastPassS,
      over: e.over,
      overByS: e.overByS,
    })),
    waiting: snap.waiting.map((w) => ({
      pid: w.pid,
      lane: w.lane,
      target: w.target,
      mode: w.mode,
      cores: w.cores,
      waitedS: w.waitedS,
      reason: w.reason,
    })),
    live: (snap.live ?? []).map((t) => ({ lane: t.lane, id: t.id, ageS: t.ageS, progress: t.progress })),
    runs: snap.runs.map((r) => ({ pid: r.pid, lane: r.lane, command: r.command, ageS: r.ageS, tasks: r.tasks })),
    sessions: snap.sessions.map((c) => ({ pid: c.pid, lane: c.lane, lanes: c.lanes, ageS: c.ageS })),
    orphans: snap.leftovers.runaway,
    why: snap.why,
  };
};
