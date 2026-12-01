// CPU by worktree: each process counts for the lane its command names, else for the lane of the nearest ancestor that
// has one (a run, a slot holder or a claude session root), else for '' (everything else on the machine).
import { laneOf } from './processes.mjs';

// `roots`: [{ pid, lane }]. Returns { [lane]: cores } (percent / 100), '' for unattributed processes.
export const laneCpu = ({ procs, worktrees, roots, exclude = [] }) => {
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const rootLane = new Map(roots.filter((r) => r.lane).map((r) => [r.pid, r.lane]));
  const memo = new Map();
  const laneFor = (p, depth = 0) => {
    if (memo.has(p.pid)) return memo.get(p.pid);
    let lane = laneOf(p.command, worktrees) ?? rootLane.get(p.pid);
    const parent = byPid.get(p.ppid);
    if (!lane && parent && parent.pid !== p.pid && depth < 64) lane = laneFor(parent, depth + 1);
    memo.set(p.pid, lane ?? '');
    return lane ?? '';
  };
  const out = {};
  for (const p of procs) {
    if (exclude.includes(p.pid)) continue;
    const lane = laneFor(p);
    out[lane] = (out[lane] ?? 0) + p.cpu / 100;
  }
  return out;
};
