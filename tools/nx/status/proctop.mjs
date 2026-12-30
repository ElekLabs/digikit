// The busiest processes now, grouped and attributed: the lane (worktree) a process works for, the Nx task it runs below,
// or "system" / "user app" when it belongs to no lane. Pure functions over the parsed process table.
import { attribute, programOf } from './lanecpu.mjs';
import { commandName, outsideScope } from './processes.mjs';

export const TOP_ROWS = 12;
export const OUTSIDE_MIN_CORES = 1; // a sample keeps outside groups from this use up
export const INDEXER = /^(mds_stores|mdworker)/;

// The Nx task of each process: its own environment's, else the nearest ancestor's. pid -> task | undefined.
const taskMap = (procs, extra) => {
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const memo = new Map();
  const taskOf = (p, depth = 0) => {
    if (memo.has(p.pid)) return memo.get(p.pid);
    let task = extra[p.pid]?.task;
    const parent = byPid.get(p.ppid);
    if (!task && parent && parent.pid !== p.pid && depth < 64) task = taskOf(parent, depth + 1);
    memo.set(p.pid, task);
    return task;
  };
  return new Map(procs.map((p) => [p.pid, taskOf(p)]));
};

// Rows of equal command (outside a lane) or equal command, lane and task (inside one), busiest first:
// { name, count, cores, ageS, lane, task, scope, pid, parent, tty }. `scope` is 'lane', 'system' or 'user app'.
// `pid` is the busiest process of the group; `parent` and `tty` describe it (who started it).
export const groupProcesses = ({ procs, worktrees, roots, exclude = [], extra = {} }) => {
  const lanes = attribute({ procs, worktrees, roots });
  const tasks = taskMap(procs, extra);
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const groups = new Map();
  for (const p of procs) {
    if (exclude.includes(p.pid) || p.cpu <= 0) continue;
    const lane = lanes.get(p.pid) ?? '';
    const task = lane ? tasks.get(p.pid) : undefined;
    const name = lane ? commandName(p.command) : programOf(p.command);
    const key = `${lane}\0${name}\0${task ?? ''}`;
    const g = groups.get(key) ?? { name, count: 0, cores: 0, ageS: 0, lane, task, best: p };
    g.count += 1;
    g.cores += p.cpu / 100;
    g.ageS = Math.max(g.ageS, p.ageS);
    if (p.cpu > g.best.cpu) g.best = p;
    groups.set(key, g);
  }
  return [...groups.values()]
    .map(({ best, ...g }) => {
      const parent = byPid.get(best.ppid);
      return {
        ...g,
        scope: g.lane ? 'lane' : outsideScope(best.command),
        pid: best.pid,
        parent: parent ? { pid: parent.pid, name: commandName(parent.command) } : undefined,
        tty: extra[best.pid]?.tty,
      };
    })
    .toSorted((a, b) => b.cores - a.cores);
};

export const topProcesses = (input, count = TOP_ROWS) => groupProcesses(input).slice(0, count);

// The groups outside every lane that use at least OUTSIDE_MIN_CORES, for the sample (the alert rules read these).
export const outsideGroups = (rows) =>
  rows.filter((r) => r.scope !== 'lane' && r.cores >= OUTSIDE_MIN_CORES).slice(0, 4);
