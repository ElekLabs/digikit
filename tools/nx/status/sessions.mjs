// Running `claude` sessions per worktree (no transcript is read). A session's own working directory is usually the main
// checkout while its work runs in lanes, so it belongs to the lanes its descendants run in: the worktrees named by their
// commands, the working directory of the shells below it, and the runs and slot holders below it. The directory of the
// session itself is kept only when nothing runs elsewhere. Daemon, background and native-host claude processes are no sessions.
import { isClaudeSession, laneOf, laneOfPath, subtree } from './processes.mjs';

// `known`: [{ pid, lane }] of runs and slot holders.
export const readSessions = ({ procs, cwds, worktrees, known = [] }) =>
  procs
    .filter(isClaudeSession)
    .map((p) => {
      const own = laneOfPath(cwds[p.pid], worktrees);
      const knownLane = new Map(known.map((k) => [k.pid, k.lane]));
      const below = subtree(procs, p.pid)
        .filter((q) => q.pid !== p.pid)
        .map((q) => knownLane.get(q.pid) ?? laneOf(q.command, worktrees) ?? laneOfPath(cwds[q.pid], worktrees))
        .filter(Boolean);
      const elsewhere = [...new Set(below.filter((lane) => lane !== own))];
      const lanes = elsewhere.length > 0 ? elsewhere : own ? [own] : [];
      return { pid: p.pid, lane: own, lanes, cwd: cwds[p.pid], ageS: p.ageS };
    })
    .sort((a, b) => b.ageS - a.ageS);
