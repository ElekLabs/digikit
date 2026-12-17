// CPU by worktree: each process counts for the lane its command names, else for the lane of the nearest ancestor that
// has one (a run, a slot holder, a shell whose working directory is a worktree, a claude session), else for ''
// (everything else on the machine).
import { laneOf } from './processes.mjs';

// pid -> lane ('' when none). `roots`: [{ pid, lane }]; a later root of a pid wins.
export const attribute = ({ procs, worktrees, roots }) => {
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
  return new Map(procs.map((p) => [p.pid, laneFor(p)]));
};

// Returns { [lane]: cores } (percent / 100), '' for unattributed processes.
export const laneCpu = ({ procs, worktrees, roots, exclude = [] }) => {
  const lanes = attribute({ procs, worktrees, roots });
  const out = {};
  for (const p of procs) {
    if (exclude.includes(p.pid)) continue;
    const lane = lanes.get(p.pid);
    out[lane] = (out[lane] ?? 0) + p.cpu / 100;
  }
  return out;
};

export const programOf = (command) => {
  const head = command.split(/\s--?[a-z]/)[0].trim();
  const app = /\/([^/]+)\.app\//.exec(head)?.[1];
  return app ?? head.split(/\s/)[0].split('/').pop();
};

// The programs using the most CPU among the processes no lane claims: [{ name, cores }], largest first.
export const topUnattributed = ({ procs, worktrees, roots, exclude = [] }, count = 5) => {
  const lanes = attribute({ procs, worktrees, roots });
  const by = new Map();
  for (const p of procs)
    if (lanes.get(p.pid) === '' && !exclude.includes(p.pid))
      by.set(programOf(p.command), (by.get(programOf(p.command)) ?? 0) + p.cpu / 100);
  return [...by]
    .map(([name, cores]) => ({ name, cores }))
    .filter((r) => r.cores >= 0.05)
    .toSorted((a, b) => b.cores - a.cores)
    .slice(0, count);
};
