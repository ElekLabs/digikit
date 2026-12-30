// Live launcher runs per worktree: the launcher (tools/nx/nx.mjs) and gate (tools/nx/gate.mjs) processes, matched
// to the run log `out/runs/nx/<stamp>-<pid>.log` that carries the launcher pid, and the task counts of that log.
import { parseRunLog } from '../device-timings.mjs';
import { laneOf, laneOfPath, subtree, summarize } from './processes.mjs';

export const LAUNCHER = /tools\/nx\/(nx|gate)\.mjs/;

// The lane of a run root: its command, then the working directory of the root (a shell that only carries the launcher
// text), then the commands below it.
const runLane = (p, procs, worktrees, cwds) =>
  laneOf(p.command, worktrees) ??
  laneOfPath(cwds[p.pid], worktrees) ??
  subtree(procs, p.pid)
    .map((q) => laneOf(q.command, worktrees) ?? laneOfPath(cwds[q.pid], worktrees))
    .find(Boolean);

// The log of a run: named by the pid of the launcher (the root or a process below it), else the newest log of the lane.
const runLog = (io, lane, pids, worktrees) => {
  for (const root of lane ? [lane] : worktrees) {
    const dir = `${root}/out/runs/nx`;
    const names = (io.readdir(dir) ?? []).filter((n) => n.endsWith('.log'));
    const own = names.find((n) => pids.some((pid) => n.endsWith(`-${pid}.log`)));
    if (own) return { lane: root, log: `${dir}/${own}` };
    if (lane && names.length) return { lane, log: `${dir}/${names.toSorted().at(-1)}` };
  }
  return { lane };
};

// The launcher part of a command: a shell root (`sh -c trap ...; node tools/nx/nx.mjs ...`) shows what it runs.
const launcherText = (command) => /(\S*tools\/nx\/(nx|gate)\.mjs.*)$/.exec(command)?.[1] ?? command;

export const readRuns = ({ io, procs, worktrees, cwds = {} }) =>
  procs
    .filter((p) => LAUNCHER.test(p.command) && !/\b(status|--help)\b/.test(p.command.split(LAUNCHER)[1] ?? ''))
    // A launcher spawns children of the same kind (gate -> nx): the outermost one is the run.
    .filter((p) => !procs.some((q) => q.pid === p.ppid && LAUNCHER.test(q.command)))
    .map((p) => {
      const { lane, log } = runLog(
        io,
        runLane(p, procs, worktrees, cwds),
        subtree(procs, p.pid).map((q) => q.pid),
        worktrees,
      );
      const tasks = log ? parseRunLog(io.read(log) ?? '', log.split('/').pop()) : undefined;
      const done = tasks?.tasks ?? [];
      return {
        pid: p.pid,
        lane,
        command: summarize(launcherText(p.command), worktrees),
        ageS: p.ageS,
        log,
        tasks: tasks && {
          ok: done.filter((t) => !t.failed).length,
          fail: done.filter((t) => t.failed).length,
          cached: done.filter((t) => t.cached).length,
        },
      };
    });
