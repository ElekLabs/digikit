// The one owner of the split of a gate run into shards (CI runs the `test` level as parallel jobs: docs/TESTING.md "CI shards").
// A shard takes whole projects: a project's tasks stay together, so the builds they share are made once in that shard.
// With recorded weights the projects go greedily, heaviest first, to the lightest shard; without, by a stable hash of the name.
// Pure and deterministic: the same inputs give the same split in every shard, which is what makes the shards disjoint and complete.

/** The project of a task id `project:target` (the target may hold a colon, a project name does not). */
export const projectOf = (task) => task.slice(0, task.indexOf(':'));

// FNV-1a over the project name.
export function hashOf(name) {
  let h = 0x811c9dc5;
  for (let i = 0; i < name.length; i++) {
    h ^= name.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h;
}

/**
 * The shard (1-based) of every project of `tasks`.
 * `weights`: project -> weight (seconds of its tasks and of the builds they depend on); a project without one counts as the mean of the
 * known ones. An empty or absent `weights` means the hash split. `pinned`: project -> shard, for projects that must run in one place.
 */
export function assignProjects(tasks, count, { weights, pinned = {} } = {}) {
  if (!Number.isInteger(count) || count < 1) throw new Error(`shard count must be a positive integer, got ${count}`);
  const projects = [...new Set(tasks.map(projectOf))].toSorted();
  const result = new Map();
  const known = weights ? projects.filter((p) => Number.isFinite(weights[p])) : [];
  const load = Array(count).fill(0);
  const free = [];
  for (const project of projects) {
    const at = pinned[project];
    if (at === undefined) free.push(project);
    else {
      if (!Number.isInteger(at) || at < 1 || at > count)
        throw new Error(`${project} is pinned to shard ${at} of ${count}`);
      result.set(project, at);
    }
  }
  if (!known.length) {
    for (const project of free) result.set(project, (hashOf(project) % count) + 1);
    return result;
  }
  const mean = known.reduce((sum, p) => sum + weights[p], 0) / known.length;
  const weight = (p) => (Number.isFinite(weights[p]) ? weights[p] : mean);
  for (const [project, at] of result) load[at - 1] += weight(project);
  const order = free.toSorted((a, b) => weight(b) - weight(a) || (a < b ? -1 : 1));
  for (const project of order) {
    const lightest = load.indexOf(Math.min(...load));
    result.set(project, lightest + 1);
    load[lightest] += weight(project);
  }
  return result;
}

/** The tasks of shard `index` (1-based) of `count`, in their given order. */
export function shardTasks(tasks, index, count, options = {}) {
  if (!Number.isInteger(index) || index < 1 || index > count) throw new Error(`shard ${index} is not in 1..${count}`);
  const of = assignProjects(tasks, count, options);
  return tasks.filter((task) => of.get(projectOf(task)) === index);
}

/** `N/M` (or `N`, with the count from `fallbackCount`) to `{ index, count }`; throws on anything else. */
export function parseShard(text) {
  const m = /^(\d+)\/(\d+)$/.exec(String(text).trim());
  if (!m) throw new Error(`shard must be N/M, got "${text}"`);
  const [index, count] = [Number(m[1]), Number(m[2])];
  if (count < 1 || index < 1 || index > count) throw new Error(`shard ${index}/${count} is out of range`);
  return { index, count };
}
