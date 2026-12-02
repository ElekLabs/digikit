// One snapshot of the machine and its Nx runs. `deps` supplies every outside read (tools/nx/status/system.mjs builds
// the real ones; tests pass fakes), so the classification here is pure.
import { machineSnapshot } from './machine.mjs';
import { attribute, laneCpu, topUnattributed } from './lanecpu.mjs';
import { liveTasks } from './livetasks.mjs';
import { readProgress } from './testprogress.mjs';
import { groupProcesses, outsideGroups, TOP_ROWS } from './proctop.mjs';
import { readLeftovers, readOtherLoad } from './load.mjs';
import { readLocks } from './locks.mjs';
import { laneOfPath, parsePs } from './processes.mjs';
import { readRuns } from './runs.mjs';
import { readSessions } from './sessions.mjs';
import { readHolders, readWaiters } from './slots.mjs';
import { whyIdle } from './why.mjs';
import { describeRun, failureWarning, lastFullRun, parseRecord, staleness } from '../safety-net/record.mjs';

export const takeSnapshot = (deps) => {
  const { io, now, worktrees } = deps;
  const procs = parsePs(deps.ps);
  const emulators = readHolders({ io, dir: deps.slotDir, procs, now });
  const waiting = readWaiters({ io, dir: deps.slotDir, now });
  const runs = readRuns({ io, procs, worktrees, cwds: deps.cwds ?? {} });
  const locks = readLocks({ io, dir: deps.benchDir, procs, now });
  const other = readOtherLoad({
    procs,
    worktrees,
    ours: [...emulators.map((e) => e.pid), ...runs.map((r) => r.pid)],
    self: deps.self,
  });
  const leftovers = readLeftovers({ procs });
  const cwds = deps.cwds ?? {};
  const known = [...runs, ...emulators].map((r) => ({ pid: r.pid, lane: r.lane }));
  const sessions = readSessions({ procs, cwds, worktrees, known, extra: deps.extra ?? {}, titles: deps.titles ?? {} });
  // Roots of lane attribution, weakest first: a session's own directory, the directory of every process we resolved
  // one for, then runs and slot holders.
  const roots = [
    ...sessions.map((c) => ({ pid: c.pid, lane: c.lane })),
    ...Object.entries(cwds).map(([pid, dir]) => ({ pid: Number(pid), lane: laneOfPath(dir, worktrees) })),
    ...known,
  ];
  const attribution = { procs, worktrees, roots, exclude: [deps.self] };
  const live = liveTasks({ procs, extra: deps.extra ?? {}, lanes: attribute(attribution) }).map((t) => ({
    ...t,
    progress: readProgress({ io, lane: t.lane, task: t.id, now }),
  }));
  const rows = groupProcesses({ ...attribution, extra: deps.extra ?? {} });
  // The full-key safety net: the last run and the staleness warning (tools/nx/safety-net/record.mjs).
  const record = parseRecord(deps.commonDir ? (io.read(`${deps.commonDir}/safety-net.json`) ?? '') : '');
  const lastRun = lastFullRun(record);
  const snapshot = {
    at: now,
    safetyNet: {
      line: describeRun(lastRun, now),
      warning:
        staleness({ record, now, mergesBehind: lastRun ? deps.mergesBehind?.(lastRun.commit) : undefined }) ??
        failureWarning(record),
    },
    machine: machineSnapshot({
      cores: deps.cores,
      load: deps.load,
      busy: deps.busy,
      emulators,
      capacity: deps.capacity,
      reserve: deps.reserve,
    }),
    runs,
    live,
    emulators,
    waiting,
    locks,
    other,
    leftovers,
    sessions,
    laneCpu: laneCpu(attribution),
    otherTop: topUnattributed(attribution),
    top: rows.slice(0, TOP_ROWS),
    outside: outsideGroups(rows),
  };
  return { ...snapshot, why: whyIdle(snapshot) };
};
