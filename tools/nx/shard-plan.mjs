// From the task graph of one Nx command to this shard's part of it (the split itself is shard.mjs).
import { readFileSync } from 'node:fs';
import { taskRows } from './gate-history/trace-rows.mjs';
import { projectOf, shardTasks } from './shard.mjs';

// The gate's own run-many of a shard keeps the whole-repo project in shard 1: its checks (lint, format, the repo checks) read the whole tree.
export const PINNED = { workspace: 1 };

/** Seconds per `project:target` from a file: an `nx-profile.json` (Nx's trace events) or a JSON object of seconds. */
export function readDurations(file) {
  const data = JSON.parse(readFileSync(file, 'utf8'));
  if (!Array.isArray(data)) return data;
  const seconds = {};
  for (const row of taskRows(data, [])) seconds[row.key] = (seconds[row.key] ?? 0) + row.total;
  return seconds;
}

/** The ids of the graph's tasks whose target is one of `targets`. */
export const selectedTasks = (graph, targets) =>
  Object.entries(graph.tasks.tasks)
    .filter(([, task]) => targets.includes(task.target.target))
    .map(([id]) => id)
    .toSorted();

/** Weight per project: the seconds of its selected tasks and of every task they depend on, each counted once per project. */
export function projectWeights(graph, selected, seconds) {
  if (!seconds || !Object.keys(seconds).length) return undefined;
  const weights = {};
  const byProject = new Map();
  for (const id of selected) byProject.set(projectOf(id), [...(byProject.get(projectOf(id)) ?? []), id]);
  for (const [project, ids] of byProject) {
    const seen = new Set();
    const walk = [...ids];
    while (walk.length) {
      const id = walk.pop();
      if (seen.has(id)) continue;
      seen.add(id);
      walk.push(...(graph.tasks.dependencies?.[id] ?? []));
    }
    const known = [...seen].filter((id) => Number.isFinite(seconds[id]));
    if (known.length) weights[project] = known.reduce((sum, id) => sum + seconds[id], 0);
  }
  return weights;
}

/** `{ tasks, projects, how }` of shard `index`/`count` for the selected tasks of `graph`. */
export function planShard(graph, targets, index, count, seconds) {
  const selected = selectedTasks(graph, targets);
  const weights = projectWeights(graph, selected, seconds);
  const tasks = shardTasks(selected, index, count, { weights, pinned: PINNED });
  return {
    tasks,
    projects: [...new Set(tasks.map(projectOf))],
    selected: selected.length,
    how: weights && Object.keys(weights).length ? 'recorded durations' : 'hash of the project name',
  };
}

/** The arguments of an `affected` command for the `run-many` of a shard: its targets and flags, without the diff that selected the projects. */
export function shardArgs(command) {
  const out = [];
  for (let i = 1; i < command.length; i++) {
    const arg = command[i];
    if (arg === '--base' || arg === '--head') i++;
    else if (arg === '--files') while (command[i + 1] && !command[i + 1].startsWith('-')) i++;
    else out.push(arg);
  }
  return out;
}
