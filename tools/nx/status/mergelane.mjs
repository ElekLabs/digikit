// The lane (worktree path) a merge-slot holder runs its gate in. The holder string is a session or lane name, so it
// is not trusted alone: the PR's head branch (`branch` of merge-slot.json, else the branch `gh pr view` gives, found by
// the caller) is matched against the branches of the worktrees; the holder as a lane name or as a claude session pid
// is the fallback. Pure.
const name = (lane) => lane.split('/').pop();

// `worktrees`: [{ path, branch }]; `sessions`: [{ pid, lane, lanes }]; `headRef`: the PR's head branch if known.
export const mergeLane = ({ mergeSlot, worktrees, sessions = [], headRef }) => {
  if (mergeSlot?.state !== 'held') return undefined;
  const branch = mergeSlot.branch ?? headRef;
  if (branch) {
    const hit = worktrees.find((w) => w.branch === branch.replace(/^refs\/heads\//, ''));
    if (hit) return hit.path;
  }
  const holder = String(mergeSlot.holder ?? '');
  const named = worktrees.find((w) => w.path === holder || name(w.path) === holder);
  if (named) return named.path;
  const session = sessions.find((s) => String(s.pid) === holder);
  return session?.lanes?.[0] ?? session?.lane ?? undefined;
};

// Branches of the worktrees from `git worktree list --porcelain`: [{ path, branch }] (detached ones have no branch).
export const parseWorktreeBranches = (text) =>
  text
    .split('\n\n')
    .map((block) => {
      const lines = block.split('\n');
      const path = lines.find((l) => l.startsWith('worktree '))?.slice(9);
      const ref = lines.find((l) => l.startsWith('branch '))?.slice(7);
      return path ? { path, branch: ref?.replace(/^refs\/heads\//, '') } : undefined;
    })
    .filter(Boolean);

// head branch of a PR by number, cached for `ttlMs`; `run(pr)` returns it or undefined.
export const headRefCache = (run, ttlMs = 600_000, now = Date.now) => {
  const cache = new Map();
  return (pr) => {
    const hit = cache.get(pr);
    if (hit && now() - hit.at < ttlMs) return hit.ref;
    const ref = run(pr);
    cache.set(pr, { at: now(), ref });
    return ref;
  };
};
