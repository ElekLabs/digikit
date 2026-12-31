// What a change selects for a gate: the device tasks (the rules are device-selection.mjs) and the Nx calls that run exactly them.
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { DEVICE_DATA, FAN_OUT_LIMIT, OWNER_PARTS, SHARED_GLOBS } from './device-owners.mjs';
import { basicRunsOf, selectDeviceTests } from './device-selection.mjs';
import { primaryDevice } from './primary-device.mjs';
import { projectsOfNodes } from './project-graph.mjs';
import { loadAreas } from './runtime-areas.mjs';

// The fixed cross-service basic device check (tools/gate/device-check-basic, docs/TESTING.md "Basic device check").
export const DEVICE_CHECK_BASIC = { project: 'gate-device-check-basic', target: 'device' };

const pairOf = (id) => {
  const at = id.lastIndexOf(':');
  return { project: id.slice(0, at), target: id.slice(at + 1) };
};

export const loadProjects = (root) => {
  const dir = resolve(root, process.env.DIGI_SUBSET_DIR ?? 'out/runs/test-subset');
  mkdirSync(dir, { recursive: true });
  // One file per call: out/ is shared by the lanes, so a fixed name let a session read the graph another tree had just written.
  const file = resolve(dir, `graph-${process.pid}.json`);
  const done = spawnSync('node', ['tools/nx/nx.mjs', 'graph', `--file=${file}`], {
    cwd: root,
    encoding: 'utf8',
  });
  if (done.status !== 0) throw new Error(`nx graph failed:\n${done.stdout}${done.stderr}`);
  try {
    return projectsOfNodes(JSON.parse(readFileSync(file, 'utf8')).graph.nodes);
  } finally {
    rmSync(file, { force: true });
  }
};

const defaultGit = (root, ...args) => {
  const done = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(`git ${args.join(' ')} failed:\n${done.stderr}`);
  return done.stdout.split('\n').filter(Boolean);
};

// Files changed since `base`, as `nx affected --base` sees them: the tracked diff of the working tree against the merge base of
// `base` and HEAD, plus the untracked files unless `untracked` is false (the gate: an untracked build dir must not select device
// tests). With `head` (DIGI_GATE_HEAD, a plan replay) the diff is `merge-base(base, head)..head` and the working tree does not
// count. `renames: false` lists a moved file under both paths.
export const changedFiles = (root, base, { untracked = true, git = defaultGit, head, renames = true } = {}) => {
  const mergeBase = git(root, 'merge-base', base, head ?? 'HEAD').at(0);
  const list = renames ? ['--name-only'] : ['--name-only', '--no-renames'];
  const tracked = git(root, 'diff', ...list, mergeBase ?? base, ...(head ? [head] : []));
  if (head) return { files: [...new Set(tracked)], ignoredUntracked: 0 };
  const loose = git(root, 'ls-files', '--others', '--exclude-standard');
  return {
    files: [...new Set(untracked ? [...tracked, ...loose] : tracked)],
    ignoredUntracked: untracked ? 0 : loose.length,
  };
};

// The device runs of the basic device check, from the dependencies of its target in the graph.
const basicDeviceRuns = (projects) =>
  (projects.find((p) => p.name === DEVICE_CHECK_BASIC.project)?.targetDeps?.[DEVICE_CHECK_BASIC.target] ?? []).flatMap(
    (d) =>
      (d.projects ?? [])
        .flatMap((name) =>
          name.startsWith('tag:')
            ? projects.filter((p) => p.tags?.includes(name.slice('tag:'.length))).map((p) => p.name)
            : [name],
        )
        .map((name) => `${name}:${d.target}`),
  );

/**
 * What the changed files since `base` select: the `tests`, `conformance`, `suites` and `basic` reasons of selectDeviceTests,
 * `runs` (the `{ project, target }` tasks to run, with `basicRuns`: the runs picked from the basic device check) and `pairs` (the
 * same with that check named as its one aggregate, for test:changed). `gate`: ignore untracked files. `allDevices`: no
 * primary-device cut.
 */
export const selectTasks = (root, projects, { base, gate = false, allDevices = false }) => {
  const head = process.env.DIGI_GATE_HEAD === '' ? undefined : process.env.DIGI_GATE_HEAD;
  const { files: changed, ignoredUntracked } = changedFiles(root, base, {
    untracked: !gate,
    head,
    renames: false,
  });
  if (ignoredUntracked)
    console.warn(
      `gate: ${ignoredUntracked} untracked file(s) ignored; a change to untracked inputs needs named targets`,
    );
  const primary = primaryDevice(root);
  const picked = selectDeviceTests({
    projects,
    changed,
    areas: loadAreas(),
    shared: SHARED_GLOBS,
    parts: OWNER_PARTS,
    primary,
    allDevices,
  });
  const basicRuns = basicRunsOf({
    projects,
    runs: picked.basic.length ? basicDeviceRuns(projects) : [],
    changed,
    deviceData: DEVICE_DATA,
    primary,
    allDevices,
  });
  const unique = (ids) => [...new Set(ids)].map(pairOf);
  const tests = picked.tests.flatMap((t) => t.targets.map((target) => `${t.project}:${target}`));
  const others = [...picked.conformance, ...picked.suites].map((t) => t.id);
  const check = picked.basic.length ? [`${DEVICE_CHECK_BASIC.project}:${DEVICE_CHECK_BASIC.target}`] : [];
  return {
    ...picked,
    changed,
    primary,
    allDevices,
    basicRuns,
    pairs: unique([...tests, ...check, ...others]),
    runs: unique([...tests, ...basicRuns, ...others]),
  };
};

// The fan-out decision: `{ count, limit, top }` when more than `limit` device test files are selected, else undefined. A shared
// input (a toolchain pin, a build recipe) can select every device test; a run that wide is a decision (`--wide`), not an accident.
export const fanOut = (tests, limit = FAN_OUT_LIMIT) => {
  if (tests.length <= limit) return undefined;
  const per = new Map();
  for (const t of tests) for (const file of new Set(t.why.map((w) => w.file))) per.set(file, (per.get(file) ?? 0) + 1);
  const top = [...per].map(([file, selects]) => ({ file, selects }));
  top.sort((a, b) => b.selects - a.selects || a.file.localeCompare(b.file));
  return { count: tests.length, limit, top: top.slice(0, 5) };
};

// The `run-many` calls of the pairs, as few as they allow. A call runs the cross product of its projects and targets (Nx skips a
// project without the target), so a target that a project of the shared call has without it being selected gets its own call.
export const invocations = (pairs, projects) => {
  if (!pairs.length) return [];
  const have = new Map(projects.map((p) => [p.name, new Set(p.targets)]));
  const wanted = new Set(pairs.map((p) => `${p.project}:${p.target}`));
  const targets = [...new Set(pairs.map((p) => p.target))];
  const namesOf = (ts) => [...new Set(ts.flatMap((t) => pairs.filter((p) => p.target === t).map((p) => p.project)))];
  const call = (ts) => ['run-many', '-t', ts.join(','), '-p', namesOf(ts).join(',')];
  let together = targets;
  for (;;) {
    const names = namesOf(together);
    const bad = together.find((t) => names.some((n) => have.get(n)?.has(t) && !wanted.has(`${n}:${t}`)));
    if (bad === undefined) break;
    together = together.filter((t) => t !== bad);
  }
  const alone = targets.filter((t) => !together.includes(t));
  return [...(together.length ? [together] : []), ...alone.map((t) => [t])].map(call);
};
