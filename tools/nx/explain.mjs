// The one reader of `nx affected --explain=FILE` (docs/TESTING.md "Nx gate"): which tasks Nx reaches, and by what.
// The file is `{ affected, upstream, ... }`, task id -> reasons: `input-file` (a changed file under an input glob), `project-configuration`
// and `deleted-project-configuration` (a project.json), and `dependent-output` (a task it depends on is affected: the producer).
// Raw, the file says "everything" for almost any change: every card-based device run depends on the module packs, the CLI and the committed
// objects. The cut below ends the walk at a producer whose bytes did not change, with facts already known to the gate:
//   - a producer whose outputs are all committed objects (`build/*.dko.json`, with their `.dko.prov.json` sidecars) passes the walk on when one of them differs from the base
//     beyond provenance (`differs`), else ends it: with `objects-check` green, an unchanged object means the edit is invisible to the device;
//   - any other producer (a pack, a CLI, a daemon) passes it on when one of its own reasons is live, or one of its producers is;
//   - a changed file is live unless it selects nothing (`ignored`: provenance-only objects, files that feed only unchanged objects); the
//     ignore applies to producer tasks only, the ones the walk passes through: a task without outputs (a test device run) that lists the file
//     as an input of its own keeps it;
//   - a project.json change is live for a task of tests when it is not metadata-only, and for any other task when it changes more than
//     the test records; a deleted project.json is never live (its tasks are gone; a task still naming it fails the graph);
//   - any other reason (a lockfile moving the ecosystem, external dependencies) is live.

import { readFileSync } from 'node:fs';

export const COMMITTED_OBJECT = /\/build\/[^/]+\.dko\.(prov\.)?json$/;

/** The task ids of an explain file: the requested tasks and their affected dependencies (the device runs). */
export const explainedTasks = (explain) => [
  ...Object.keys(explain.affected ?? {}),
  ...Object.keys(explain.upstream ?? {}),
];

/** The parsed explain file at `file`. `{}` when Nx wrote none (ENOENT: nothing is affected); an unreadable or malformed file throws,
 * it must not read as "nothing reached". */
export const readExplain = (file) => {
  try {
    return JSON.parse(readFileSync(file, 'utf8'));
  } catch (error) {
    if (error?.code === 'ENOENT') return {};
    throw new Error(`cannot read the explain file ${file} of nx affected: ${error.message}`);
  }
};

/** task id -> reasons, over `affected` and `upstream`. */
export const reasonsOf = (explain) => new Map(Object.entries({ ...explain.upstream, ...explain.affected }));

/** The changed files Nx names as the reason of some task: an input file, a project.json, a lockfile (every reason but `dependent-output`). */
export const reasonFiles = (reasons) =>
  new Set([...reasons.values()].flatMap((rs) => rs.filter((r) => r.file).map((r) => r.file)));

// The declared outputs of task `id` as repository paths, or undefined for a task that produces no artifact (a test task, a check).
const outputsOf = (id, byName) => {
  const at = id.indexOf(':');
  const project = byName.get(id.slice(0, at));
  const target = id.slice(at + 1);
  const outputs = project?.config?.[target]?.outputs;
  if (!outputs?.length || target.startsWith('test-')) return undefined;
  return outputs.map((o) => o.replace('{workspaceRoot}/', '').replace('{projectRoot}/', `${project.root}/`));
};

/** `feeds(file)`: `{ objects, artifact }` for a changed file that is an input of a task with outputs: the committed objects of the tasks it
 * feeds, and whether it also feeds an uncommitted artifact (a pack, a daemon, a CLI). Undefined when the file feeds no such task. */
export const fileFeeds = (reasons, projects) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const table = new Map();
  for (const [id, rs] of reasons) {
    const outputs = outputsOf(id, byName);
    if (!outputs) continue;
    const objects = outputs.filter((o) => COMMITTED_OBJECT.test(o));
    for (const r of rs) {
      if (r.kind !== 'input-file') continue;
      const entry = table.get(r.file) ?? { objects: [], artifact: false };
      table.set(r.file, entry);
      for (const o of objects) if (!entry.objects.includes(o)) entry.objects.push(o);
      if (objects.length < outputs.length) entry.artifact = true;
    }
  }
  return (file) => table.get(file);
};

/**
 * The changed files the object-gated rule may drop. A device test file is never one: the objects it feeds say nothing about the assertions it holds.
 * `isDocumentation(file)` marks a file that selects nothing at all.
 */
export const objectGateCandidates = (files, isDocumentation) =>
  files.filter((f) => !f.endsWith('.dko.json') && !isDocumentation(f) && !f.endsWith('.device.test.ts'));

/**
 * Splits the changed files by the object-gated rule: a file that feeds only committed objects, none of which differs from the base, selects
 * nothing. Pure. `feeds`: fileFeeds' result. `differs`: the changed files (a new or removed object counts).
 * Returns `{ unchanged: [{ file, objects }], kept }`.
 */
export const objectGated = (files, feeds, differs) => {
  const unchanged = [];
  const kept = [];
  for (const file of files) {
    const f = feeds(file);
    if (f && f.objects.length && !f.artifact && !f.objects.some((o) => differs.has(o)))
      unchanged.push({ file, objects: f.objects });
    else kept.push(file);
  }
  return { unchanged, kept };
};

/**
 * The live reasons of every task, after the cut: `Map(task id -> { direct: Set of changed files, built: Set of changed files })`, the tasks that
 * carry none left out. `direct`: the files the task lists as its own inputs (a project.json counts); `built`: the files that reach it through the
 * producers whose bytes changed (the walk passes a producer by the rules above). `projects`: the nodes of the Nx graph (`name`, `root`, `config`).
 * `differs`: the changed files (an object that differs is itself a root of what it feeds). `ignored`: changed files that select nothing. `configChange(file)`: `projectJsonChange` of a changed project.json.
 */
export const reachRoots = (reasons, projects, { differs, ignored, configChange }) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const memo = new Map();
  const changes = new Map();
  const change = (file) => {
    if (!changes.has(file)) changes.set(file, configChange(file));
    return changes.get(file);
  };
  // The live files of one reason, as { direct } or { built } sets; empty when the reason is dead.
  const live = (id, r) => {
    if (r.kind === 'dependent-output') return { built: passes(r.producer) };
    if (r.kind === 'input-file') return ignored.has(r.file) && outputsOf(id, byName) ? {} : { direct: [r.file] };
    if (r.kind === 'deleted-project-configuration') return {};
    // any other kind (a lockfile moving the ecosystem, external dependencies) can change what a build makes
    if (r.kind !== 'project-configuration') return { direct: [r.file ?? r.kind] };
    const c = change(r.file);
    return (outputsOf(id, byName) ? c.all : !c.metadataOnly) ? { direct: [r.file] } : {};
  };
  const roots = (id) => {
    if (!memo.has(id)) memo.set(id, { direct: new Set(), built: new Set() });
    else return memo.get(id);
    const own = memo.get(id);
    for (const r of reasons.get(id) ?? []) {
      const got = live(id, r);
      for (const f of got.direct ?? []) own.direct.add(f);
      for (const f of got.built ?? []) own.built.add(f);
    }
    return own;
  };
  // The files that reach a producer: its own live reasons and those of its producers; a producer of committed objects only when one differs.
  const passes = (producer) => {
    const outputs = outputsOf(producer, byName);
    const committed = outputs?.every((o) => COMMITTED_OBJECT.test(o));
    const moved = committed ? outputs.filter((o) => differs.has(o)) : [];
    if (committed && !moved.length) return [];
    const got = roots(producer);
    return [...moved, ...got.direct, ...got.built];
  };
  return new Map(
    [...reasons.keys()].map((id) => [id, roots(id)]).filter(([, r]) => r.direct.size || r.built.size),
  );
};

/** The tasks that carry a live reason, after the cut (the keys of `reachRoots`). */
export const reachedTasks = (reasons, projects, ctx) => new Set(reachRoots(reasons, projects, ctx).keys());
