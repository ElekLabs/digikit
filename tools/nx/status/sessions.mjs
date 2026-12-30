// Running `claude` sessions per worktree (no transcript is read). A session's own working directory is usually the main
// checkout while its work runs in lanes, so it belongs to the lanes its descendants run in: the worktrees named by their
// commands, the working directory of the shells below it, and the runs and slot holders below it. The directory of the
// session itself is kept only when nothing runs elsewhere. Daemon, background and native-host claude processes are no sessions.
import { isClaudeSession, laneOf, laneOfPath, subtree } from './processes.mjs';

// `known`: [{ pid, lane }] of runs and slot holders.
// `extra`: { pid: { task } } of the Nx tasks' environment; `titles`: { pid: { title, name } }. `tasks` are the Nx tasks
// running below the session, `gate` whether the merge gate (tools/nx/gate.mjs) runs below it.
const GATE = /tools\/nx\/gate\.mjs/;
export const readSessions = ({ procs, cwds, worktrees, known = [], extra = {}, titles = {} }) =>
  procs
    .filter(isClaudeSession)
    .map((p) => {
      const own = laneOfPath(cwds[p.pid], worktrees);
      const knownLane = new Map(known.map((k) => [k.pid, k.lane]));
      const kids = subtree(procs, p.pid).filter((q) => q.pid !== p.pid);
      const below = kids
        .map((q) => knownLane.get(q.pid) ?? laneOf(q.command, worktrees) ?? laneOfPath(cwds[q.pid], worktrees))
        .filter(Boolean);
      const elsewhere = [...new Set(below.filter((lane) => lane !== own))];
      const lanes = elsewhere.length > 0 ? elsewhere : own ? [own] : [];
      const tasks = [...new Set(kids.map((q) => extra[q.pid]?.task).filter(Boolean))];
      return {
        pid: p.pid,
        lane: own,
        lanes,
        cwd: cwds[p.pid],
        ageS: p.ageS,
        title: titles[p.pid]?.title,
        name: titles[p.pid]?.name,
        tasks,
        gate: kids.some((q) => GATE.test(q.command)),
      };
    })
    .toSorted((a, b) => b.ageS - a.ageS);
