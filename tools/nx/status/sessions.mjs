// Running `claude` sessions per worktree: the working directory of each interactive claude process (no transcript is
// read). Daemon, background and native-host processes of claude are not sessions.
import { isClaudeSession, laneOfPath } from './processes.mjs';

export const readSessions = ({ procs, cwds, worktrees }) =>
  procs
    .filter(isClaudeSession)
    .map((p) => ({ pid: p.pid, lane: laneOfPath(cwds[p.pid], worktrees), cwd: cwds[p.pid], ageS: p.ageS }))
    .sort((a, b) => b.ageS - a.ageS);
