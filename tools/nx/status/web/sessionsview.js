// Claude sessions as text: the label under a lane, the row of the Sessions panel and what a session runs. Pure (no DOM).
const base = (path) => (path ? path.split('/').pop() : '');

// "Test performance optimization · digitakt2-c0": the title, then the name (the pid when it has none).
export const sessionLabel = (c) => `${c.title ?? 'claude session'} · ${c.name ?? `pid ${c.pid}`}`;

// The timeline's label of a lane: "<lane> · <branch>", the lane alone without a branch.
export const laneLabel = (lane) => (lane.branch ? `${lane.name} · ${lane.branch}` : lane.name);

// What the session runs: the merge gate (with the slot's PR when it holds the slot), else the Nx targets, else idle.
export const sessionRuns = (c, mergeSlot) => {
  const parts = [];
  if (c.gate) parts.push(mergeSlot?.state === 'held' && mergeSlot.pr ? `merge gate #${mergeSlot.pr}` : 'merge gate');
  const tasks = c.tasks ?? [];
  if (tasks.length > 0)
    parts.push(`${tasks.slice(0, 3).join(', ')}${tasks.length > 3 ? ` +${tasks.length - 3} more` : ''}`);
  return parts.length > 0 ? parts.join('; ') : 'idle';
};

// One row of the Sessions panel: { label, home, lanes, runs }.
export const sessionRow = (c, mergeSlot) => ({
  label: sessionLabel(c),
  home: base(c.cwd),
  lanes: (c.lanes ?? []).map(base).join(', ') || '-',
  runs: sessionRuns(c, mergeSlot),
});
