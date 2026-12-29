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
import { HARNESS_GROUPS } from './device-owners.mjs';

// The device and check targets whose affected tasks `test:fanout` and the gate plans (test-plans.mjs) record.
export const DEVICE_AFFECTED_TARGETS = [
  'test-device',
  'test-conformance',
  'smoke',
  'pins',
  'device',
  ...HARNESS_GROUPS.map((g) => g.deviceCheck),
].join(',');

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
    throw new Error(`cannot read the explain file ${file} of nx affected: ${error.message}`, { cause: error });
  }
};

/** task id -> reasons, over `affected` and `upstream`. */
export const reasonsOf = (explain) => new Map(Object.entries({ ...explain.upstream, ...explain.affected }));

// The declared outputs of task `id` as repository paths, or undefined for a task that produces no artifact (a test task, a check).
const outputsOf = (id, byName) => {
  const at = id.indexOf(':');
  const project = byName.get(id.slice(0, at));
  const target = id.slice(at + 1);
  const outputs = project?.config?.[target]?.outputs;
  if (!outputs?.length || target.startsWith('test-')) return undefined;
  return outputs.map((o) => o.replace('{workspaceRoot}/', '').replace('{projectRoot}/', `${project.root}/`));
};

/**
 * The tasks that carry a live reason, after the cut. `projects`: the nodes of the Nx graph (`name`, `root`, `config`).
 * `differs`: the changed files. `ignored`: changed files that select nothing. `configChange(file)`: `projectJsonChange` of a changed project.json.
 */
export const reachedTasks = (reasons, projects, { differs, ignored, configChange }) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const memo = new Map();
  const changes = new Map();
  const change = (file) => {
    if (!changes.has(file)) changes.set(file, configChange(file));
    return changes.get(file);
  };
  const live = (id, r) => {
    if (r.kind === 'dependent-output') return passes(r.producer);
    if (r.kind === 'input-file') return !(ignored.has(r.file) && outputsOf(id, byName));
    if (r.kind === 'deleted-project-configuration') return false;
    // any other kind (a lockfile moving the ecosystem, external dependencies) can change what a build makes
    if (r.kind !== 'project-configuration') return true;
    const c = change(r.file);
    return outputsOf(id, byName) ? c.all : !c.metadataOnly;
  };
  const reached = (id) => {
    if (!memo.has(id)) memo.set(id, false);
    else return memo.get(id);
    const yes = (reasons.get(id) ?? []).some((r) => live(id, r));
    memo.set(id, yes);
    return yes;
  };
  const passes = (producer) => {
    const outputs = outputsOf(producer, byName);
    if (outputs?.every((o) => COMMITTED_OBJECT.test(o))) return outputs.some((o) => differs.has(o));
    return reached(producer);
  };
  return new Set([...reasons.keys()].filter(reached));
};
