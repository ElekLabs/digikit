// `mise run test:subset -- [<project...>] [--base REF] [--why] [--run] [--prebuild] [--exclude-deps] [--gate]`: the device tests of the given projects as Nx leaf
// targets, plus gate-smoke and gate-pins when Nx `affected` selects them (against --base, else DIGI_GATE_BASE, else origin/main, as gate.mjs;
// if the affected call fails it stops with one line naming the base). Without --run it prints them and how many start at once by DSP
// mode; with --run it runs them through `pnpm nx:pilot run-many` (DIGI_EMU_SLOTS and the other emulator settings pass through the environment).
// A named project selects its own device tests and the tests of every project that names it in `implicitDependencies`.
// `--why` adds a line to each selected file: the names that selected it, and the changed files that selected it with `--base`.
// `--base REF` (and `--gate`) adds the tests the changed files select by ownership (tools/nx/device-owners.mjs, docs/TESTING.md
// "Device test selection"): the owned tests of the touched projects, the tests that name them, the tests that load a changed fixture
// and the tests that import a changed file, plus the basic device check gate-device-check-basic when `affected` selects a device test. Runtime
// source files are decided by area first (tools/nx/runtime-areas.json, docs/TESTING.md "Runtime areas"): the mapped tests of the area, or none for a host-proven
// file (a file in neither fails the gate). A changed path no project owns, or that no test names, selects nothing and is printed. What `affected` selects and the gate skips is listed.
import { detailsWriter } from './failures.mjs';
import { spawnSync } from 'node:child_process';
import { deviceGate } from './device-ready.mjs';
import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { basename, dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { configsOf, preflight, problemLine, workspaceFacts } from './rig-preflight.mjs';
import { deviceParallel, emulatorBudget, startAtOnce, workCores } from './resources.mjs';
import { testImportInputs, trackedImporters } from './ts-imports.mjs';
import { fileAtRef } from './file-at-ref.mjs';
import { gateContext, stopOnGateError } from './gate-context.mjs';
import {
  closureInputs,
  fileFeeds,
  objectGateCandidates,
  objectGated,
  readExplain,
  reachedTasks,
  reasonFiles,
  reasonsOf,
} from './explain.mjs';
import { lazyAbi } from './abi-class.mjs';
import { isTestCode } from './test-source.mjs';
import { isStripped } from './device-test-keys.mjs';
import { sameProgram } from './device-js.mjs';
import { manifestSettingsMoved, registryMoved } from './lock-registry.mjs';
import { gainedEdge, resolutionAt, resolutionMoved } from './cargo-resolution.mjs';
import { areaSelection, classify, loadAreas, portAreaSelection } from './runtime-areas.mjs';
import { breakingConformance, narrowToPrimary, primaryDevice } from './primary-device.mjs';
import { estimateLines, medians, wallShare } from './estimate.mjs';
import { readRunsFrom } from './gate-history/database.mjs';
import { cacheLines, localCacheDir, parseHashes, reruns, statusOf } from './cache-status.mjs';
import { builderMoved, isBuilderFile, provenLines, splitReprove, unreadableLine, unreadableTasks } from './reprove.mjs';
import { objectsIndex } from './objects-index.mjs';
import {
  DEVICES,
  FAN_OUT_LIMIT,
  harnessGroupOf,
  HARNESS_GROUPS,
  leavesOf,
  ownedConformance,
  ownershipSelection,
  projectJsonChange,
} from './device-owners.mjs';
import { projectsOfNodes } from './project-graph.mjs';
import { meetsSets, patchSetsOf } from './device-tables.mjs';
import { recordDir, runMeta, selectionRecord, writeSelection } from './selection-record.mjs';
import { runShadow } from './tia/shadow.ts';
import { diffArgs } from './lock-touched.mjs';

export { DEVICES, FAN_OUT_LIMIT };

// Gate projects whose suites join a subset when `affected` selects them: the patchkit basicCheck matrix and the PCM pins.
export const FIXED = [
  { project: 'gate-smoke', target: 'smoke' },
  { project: 'gate-pins', target: 'pins' },
];

// The fixed cross-service basic device check of the gate (tools/gate/device-check-basic, docs/TESTING.md "Basic device check").
export const DEVICE_CHECK_BASIC = { project: 'gate-device-check-basic', target: 'device' };
// The harness group whose device check is the canary of every test-code change.
export const CANARY_GROUP = 'harness';
// The device check of a harness group (`deviceCheck` of the group in config/gate.json: two to four device runs of the primary device, a target of `gate-device-check-basic`); the same
// project, so every pair of it is the basic device check.
export const groupDeviceCheck = (name) => ({
  project: DEVICE_CHECK_BASIC.project,
  target: HARNESS_GROUPS.find((g) => g.name === name).deviceCheck,
});

// FAN_OUT_LIMIT (device-owners.mjs): the most device test files one gate run selects before it asks for `--wide`. A shared input (a
// toolchain pin, a build recipe) can select every device test; a run that wide is a decision, not an accident.

// Documentation: no device or conformance test has it in its Nx inputs, so it selects no test and no basicCheck. `AGENTS.md` is the root
// instruction file, documentation by the same rule; READMEs and skills keep the ordinary rule.
export const isDocumentationFile = (file) => file.startsWith('docs/') || file === 'AGENTS.md';

// The union of test lists by project and file; a test several rules chose keeps its first record and gains the reasons of the others.
export const mergeTests = (tests) => {
  const byKey = new Map();
  for (const t of tests) {
    const k = `${t.project}:${t.file}`;
    byKey.set(k, byKey.has(k) ? { ...byKey.get(k), why: [...(byKey.get(k).why ?? []), ...(t.why ?? [])] } : t);
  }
  return [...byKey.values()];
};

// The tests among `tests` with a device run `affected` reaches: a selected file whose device runs Nx finds unaffected runs nothing.
export const reachedTests = (tests, affected) =>
  tests.filter((t) => t.targets.some((target) => affected.has(`${t.project}:${target}`)));

// The fan-out decision: `{ count, limit, top }` when the selected device test files exceed `limit`, else undefined. `top` lists the
// changed files that selected the most files, `[{ file, selects }]`, largest first (at most `shown`).
export const fanOut = (tests, limit = FAN_OUT_LIMIT, shown = 5) => {
  if (tests.length <= limit) return undefined;
  const per = new Map();
  // A test selected by a name (`named`) and no changed file counts for that name.
  for (const t of tests) {
    const by = t.changed?.length ? t.changed : (t.named ?? []).map((n) => `named ${n}`);
    for (const file of by) per.set(file, (per.get(file) ?? 0) + 1);
  }
  const top = [...per]
    .map(([file, selects]) => ({ file, selects }))
    .toSorted((a, b) => b.selects - a.selects || a.file.localeCompare(b.file));
  return { count: tests.length, limit, top: top.slice(0, shown) };
};

// `projects`: [{ name, root, modules under test, targets: string[], metadata }] (the nodes of the Nx project graph).
// The device tests of the named projects: a project's own records and the records of every project that names it in
// `implicitDependencies`. Returns { tests: [{ project, file, named: [], changed, dsp, targets }], unknown } where `targets` are the leaf
// targets of the file, one per device (leavesOf). `unknown` lists the names that are no project or select no device test.
export const namedSelection = (names, projects) => {
  const wanted = new Set(names);
  const found = new Set();
  const tests = [];
  for (const { name, modulesUnderTest = [], targets, metadata } of projects) {
    const via = [name, ...modulesUnderTest].filter((n) => wanted.has(n));
    if (!via.length) continue;
    for (const rec of metadata?.runtimeAcceptance ?? [])
      for (const file of rec.files ?? []) {
        const leaves = leavesOf(file, targets);
        if (!leaves.length) continue;
        via.forEach((n) => found.add(n));
        tests.push({
          project: name,
          file,
          named: via,
          changed: [],
          why: via.map((detail) => ({ rule: 'named', detail })),
          dsp: rec.dsp ?? 'zero',
          targets: leaves,
        });
      }
  }
  return { tests, unknown: names.filter((n) => !found.has(n)) };
};

// The `--why` line of a selected test: the given names it has, and the changed files that selected it (`--base`).
export const whyText = (t) =>
  [
    ...t.named,
    ...t.changed.slice(0, 3).map((f) => `changed ${f}`),
    ...(t.changed.length > 3 ? [`${t.changed.length - 3} more changed`] : []),
  ].join(', ');

// The tasks of a selection by DSP mode, and how many start at once with the machine's core budget and slots.
// The device runs of the basic device check that `affected` reaches: the basic device check runs those only.
// The changed files that are inputs of the check task itself (an `input-file` reason), not of a device run it waits for.
const ownReasons = (reasons, check) =>
  (reasons?.get(`${check.project}:${check.target}`) ?? []).filter((r) => r.kind === 'input-file').map((r) => r.file);

export const reachedBasicDeviceRuns = (projects, affected, check = DEVICE_CHECK_BASIC) =>
  basicDeviceRuns(projects, check).filter((id) => affected.has(id));

export const modeSummary = (tests, work = workCores()) => {
  const count = { sharc: 0, zero: 0 };
  for (const t of tests) count[t.dsp] += t.targets.length;
  const b = emulatorBudget(work, process.env.DIGI_BUDGET);
  return { count, cores: b.budget, slots: b.tasks, once: startAtOnce(count, b.budget, b.tasks) };
};

// The `run-many` calls for the selection, as few as the task set allows. A call runs the cross product of its projects and targets (a
// project that does not have a target is skipped by Nx), so one call holds every target whose product with the call's projects is exact
// (the product is then exact, however many targets share the call). A target that another, unselected project also defines
// (a generic name such as `test-device--dn2`) gets its own call limited to its selected projects. Per-file device runs have unique
// names, so a device selection is one call and Nx runs its device runs in parallel.
// The basic device check runs cached like every other selected task: the undeclared-artifact guard, the rig preflight, the read audit and the
// weekly full CI run catch key gaps, so an uncached basicCheck run (about an hour per gate) buys too little. `test:full` still runs uncached.
export const invocations = (all, projects) => cachedInvocations(all, projects);
const cachedInvocations = (pairs, projects) => {
  if (!pairs.length) return [];
  const have = new Map(projects.map((p) => [p.name, new Set(p.targets)]));
  const wanted = new Set(pairs.map((p) => `${p.project}:${p.target}`));
  const targets = [...new Set(pairs.map((p) => p.target))];
  const selectedFor = (t) => [...new Set(pairs.filter((p) => p.target === t).map((p) => p.project))];
  const call = (ts, ns) => ['run-many', '-t', ts.join(','), '-p', ns.join(',')];
  // Drop targets from the shared call until its product is exact: a target that a project of the call defines without selecting it.
  let together = targets;
  const namesOf = (ts) => [...new Set(ts.flatMap(selectedFor))];
  for (;;) {
    const names = namesOf(together);
    const bad = together.find((t) => names.some((n) => have.get(n)?.has(t) && !wanted.has(`${n}:${t}`)));
    if (bad === undefined) break;
    together = together.filter((t) => t !== bad);
  }
  const calls = [];
  if (together.length) calls.push(call(together, namesOf(together)));
  for (const t of targets.filter((x) => !together.includes(x))) calls.push(call([t], selectedFor(t)));
  return calls;
};

// The task ids of a graph that are not the selection, and the selected ones the graph lacks: `invocations` must run exactly `pairs`.
export const taskListProblems = (taskIds, pairs) => {
  const got = new Set(taskIds);
  const want = new Set(pairs.map((p) => `${p.project}:${p.target}`));
  return { extra: [...got].filter((id) => !want.has(id)), missing: [...want].filter((id) => !got.has(id)) };
};

// `--parallel` for the calls of a run that starts emulators (resources.mjs deviceParallel).
export const withParallel = (calls, n) => calls.map((c) => [...c, `--parallel=${n}`]);

// The `{ project, target }` pairs of the dependency closure that a selection needs built first: `taskIds` (`project:target`, as the task graph
// of the selection's calls names them) minus the selected pairs themselves. A task whose target its project does not define (a configuration
// suffix) is left out.
export const prebuildPairs = (taskIds, pairs, projects) => {
  const have = new Map(projects.map((p) => [p.name, new Set(p.targets)]));
  const selected = new Set(pairs.map((p) => `${p.project}:${p.target}`));
  const out = [];
  for (const id of new Set(taskIds)) {
    const at = id.indexOf(':');
    const project = id.slice(0, at);
    const target = id.slice(at + 1);
    if (!selected.has(id) && have.get(project)?.has(target)) out.push({ project, target });
  }
  return out;
};

// `pairs` with the basic device check replaced by its device runs: the basic device check target only depends on them, so a run that excludes task dependencies
// must name the device runs itself.
export const withBasicDeviceRuns = (pairs, deviceRuns) => {
  const out = [];
  const seen = new Set();
  for (const p of pairs) {
    const own = p.project === DEVICE_CHECK_BASIC.project;
    for (const q of own ? deviceRuns.map(splitId) : [p]) {
      const id = `${q.project}:${q.target}`;
      if (!seen.has(id)) out.push(q);
      seen.add(id);
    }
  }
  return out;
};
const splitId = (id) => ({ project: id.slice(0, id.indexOf(':')), target: id.slice(id.indexOf(':') + 1) });

// The `run-many` calls that build the shared dependencies of `calls` before the host and device chains overlap, and the same `calls` that the
// device chain then runs with its dependencies excluded.
export const excludingDependencies = (calls) => calls.map((c) => [...c, '--excludeTaskDependencies']);

// `fixed`: the FIXED entries the reached set selects (see affectedFixed); the others are left out.
export const selectionPairs = (tests, projects, fixed = FIXED) => {
  const known = new Set(projects.map((p) => p.name));
  const added = fixed.filter((f) => known.has(f.project));
  return [...tests.flatMap((t) => t.targets.map((target) => ({ project: t.project, target }))), ...added];
};

// The FIXED entries whose task is among `tasks` (the reached set).
export const affectedFixed = (tasks) => FIXED.filter((f) => projectsWithTarget(tasks, f.target).includes(f.project));
// The projects among `tasks` (ids `project:target`) that run `target`.
export const projectsWithTarget = (tasks, target) =>
  [...tasks].filter((id) => id.endsWith(`:${target}`)).map((id) => id.slice(0, id.lastIndexOf(':')));

// The tasks `nx affected` selects for the device, basicCheck and pin targets against `base`: the question `mise run test:plan` asks, at the task
// level (a task is affected when an input or a dependency's output changed), not the project level of `nx show projects --affected`,
// which misses gate-smoke and gate-pins when only a dependency such as the daemons changed. Cached per base.
// `--explain` reports the affected tasks without running any: the requested aggregates are under `affected`, their per-file device runs
// under `upstream`.
// The check targets of the gate are requested too: a foundation reaches them through their own inputs (foundations.mjs `checkTargets`).
export const DEVICE_AFFECTED_TARGETS = [
  'test-device',
  'test-conformance',
  'smoke',
  'pins',
  DEVICE_CHECK_BASIC.target,
  ...HARNESS_GROUPS.map((g) => g.deviceCheck),
].join(',');
const explainCache = new Map();
/** The parsed `nx affected --explain` file against `base` (`{}` when Nx wrote none: nothing is affected). Cached per base. */
export const explainOf = (base) => {
  if (explainCache.has(base)) return explainCache.get(base);
  const root = resolve(fileURLToPath(import.meta.url), '../../..');
  const dir = resolve(root, process.env.DIGI_SUBSET_DIR || 'out/runs/test-subset');
  mkdirSync(dir, { recursive: true });
  // One file per call: out/ is shared by the lanes and sessions, so a fixed name let a call read the explain another session's
  // `nx affected` (a different base or head) had just written: a selection of 226 device runs for a change that selects 25.
  const file = resolve(dir, `affected-${process.pid}.json`);
  rmSync(file, { force: true });
  const done = spawnSync(
    'node',
    [
      'tools/nx/nx.mjs',
      'affected',
      ...diffArgs(base, process.env.DIGI_GATE_HEAD, root),
      '-t',
      DEVICE_AFFECTED_TARGETS,
      `--explain=${file}`,
    ],
    { cwd: root, encoding: 'utf8' },
  );
  if (done.status !== 0) {
    console.error(
      `test:subset: nx affected failed against base ${base}; set the base with --base REF or DIGI_GATE_BASE`,
    );
    process.exit(2);
  }
  let explain;
  try {
    explain = readExplain(file);
  } catch (error) {
    console.error(`test:subset: ${error.message}`);
    process.exit(2);
  } finally {
    rmSync(file, { force: true });
  }
  explainCache.set(base, explain);
  return explain;
};

// The device run tasks (`project:test-device--<file>--<dev>`) among `tasks`: what the old gate ran.
export const deviceRuns = (tasks) =>
  [...tasks].filter((id) => new RegExp(`^[^:]+:test-device--(?:.+--)?(?:${DEVICES.join('|')})$`).test(id));

// The conformance tasks (`project:test-conformance`) among `tasks`.
export const conformanceTasks = (tasks) => [...tasks].filter((id) => id.endsWith(':test-conformance'));

// The device runs of the basic device check, from the dependencies of its target in the graph nodes (`projects[].targetDeps`).
export const basicDeviceRuns = (projects, check = DEVICE_CHECK_BASIC) =>
  (projects.find((p) => p.name === check.project)?.targetDeps?.[check.target] ?? []).flatMap((d) =>
    (d.projects ?? [])
      .flatMap((project) =>
        project.startsWith('tag:')
          ? projects.filter((p) => p.tags?.includes(project.slice('tag:'.length))).map((p) => p.name)
          : [project],
      )
      .map((project) => `${project}:${d.target}`),
  );

// The ids of the device runs a selection runs: `chosen`'s `{ project, target }` pairs, the basic device check pair standing for the device runs of the basic device check.
export const ranDeviceRuns = (chosen, basicCheck = []) =>
  new Set(
    chosen.flatMap((p) => (p.project === DEVICE_CHECK_BASIC.project ? basicCheck : [`${p.project}:${p.target}`])),
  );

// `chosen`: the `{ project, target }` pairs of the selection (the basic device check included). Returns what `affected` selects and the gate skips,
// each as `{ id, why }`. `tests`: the selected tests (their `narrowed` device runs).
export const skippedDeviceRuns = (affected, chosen, basicCheck = [], { tests = [], primary } = {}) => {
  const run = ranDeviceRuns(chosen, basicCheck);
  const narrowed = new Set(tests.flatMap((t) => (t.narrowed ?? []).map((x) => `${t.project}:${x}`)));
  // A conformance cell that ran on the primary device only (breakingConformance) is skipped on the others.
  const primaryOnly = (id) => conformanceTasks([id]).length && run.has(`${id}--${primary}`);
  const why = (id) =>
    narrowed.has(id) || primaryOnly(id)
      ? `primary device ${primary}: other-device run of a selected file`
      : 'affected by Nx, no changed file selects it';
  return [...deviceRuns(affected), ...conformanceTasks(affected)]
    .filter((id) => !run.has(id))
    .map((id) => ({ id, why: why(id) }));
};

// `skipped`: task ids -> the line the gate prints, by project.
export const skipText = (skipped) => {
  const by = new Map();
  for (const id of skipped) by.set(id.split(':')[0], (by.get(id.split(':')[0]) ?? 0) + 1);
  const list = [...by].map(([project, n]) => `${project} ${n}`);
  return `${skipped.length} device runs and conformance tasks of ${by.size} projects: ${list.slice(0, 12).join(', ')}${list.length > 12 ? `, ${list.length - 12} more projects` : ''}`;
};

// The device runs among `device runs` (`project:test-device--...--<dev>`) of the devices in `devices` (all when null).
export const deviceRunsOfDevices = (deviceRuns, devices) =>
  devices ? deviceRuns.filter((id) => devices.some((d) => id.endsWith(`--${d}`))) : deviceRuns;

// The patch sets each device run's record declares (`patchSets`, default emulator): device run id -> names. A device run several records list gets their union.
export const setsOfDeviceRuns = (projects) => {
  const sets = new Map();
  for (const { name, targets, metadata } of projects)
    for (const rec of metadata?.runtimeAcceptance ?? [])
      for (const file of rec.files ?? [])
        for (const leaf of leavesOf(file, targets)) {
          const id = `${name}:${leaf}`;
          sets.set(id, [...new Set([...(sets.get(id) ?? []), ...patchSetsOf(rec)])]);
        }
  return sets;
};

// The device runs among `device runs` that an edit of device patch sets selects: `changed` is `{ <device>: [set names] }`; a device run joins when it is of
// a device in it and its record declares one of that device's changed sets. A device run no record names joins (it cannot be told apart).
export const deviceRunsOfSets = (deviceRuns, changed, projects) => {
  const declared = setsOfDeviceRuns(projects);
  return deviceRuns.filter((id) => {
    const sets = changed[DEVICES.find((d) => id.endsWith(`--${d}`))];
    return sets?.length && (!declared.has(id) || meetsSets(declared.get(id), sets));
  });
};

// Files changed since `base`, as `nx affected --base` sees them: the tracked diff of the working tree against the merge base of `base` and
// HEAD (commits upstream of the merge base, such as a stale local main, do not count), plus the untracked files unless `untracked` is
// false (the gate and `test:plan`: an untracked build dir or scratch file must not select device tests). `git`: runs git in `root`.
// With `head` (DIGI_GATE_HEAD: a commit of a plan replay) the diff is `merge-base(base, head)..head` and nothing of the working tree counts.
// `renames: false` lists a moved file under both paths.
export const changedFiles = (root, base, { untracked = true, git = defaultGit, head, renames = true } = {}) => {
  const [mergeBase] = git(root, 'merge-base', base, head ?? 'HEAD');
  const list = renames ? ['--name-only'] : ['--name-only', '--no-renames'];
  const tracked = git(root, 'diff', ...list, mergeBase ?? base, ...(head ? [head] : []));
  if (head) return { files: [...new Set(tracked)], ignoredUntracked: 0 };
  const loose = git(root, 'ls-files', '--others', '--exclude-standard');
  return {
    files: [...new Set(untracked ? [...tracked, ...loose] : tracked)],
    ignoredUntracked: untracked ? 0 : loose.length,
  };
};
const defaultGit = (root, ...args) => {
  const done = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(`git ${args.join(' ')} failed:\n${done.stderr}`);
  return done.stdout.split('\n').filter(Boolean);
};

// Why a `--base` selection must not run, or '': nothing changed since the base. A change that selects no device test is no problem
// (a host-only change runs none); the basic device check and the skipped list say what the gate did. For the merge gate (`gate`) an empty
// change is no problem either: there is nothing to run.
export const baseProblem = ({ base, changed, gate = false }) =>
  base && !changed.length && !gate ? `no file changed since ${base}.` : '';

// A file at `ref` (null when it does not exist there) and in the working tree (null when deleted).
const gitShow = (root, ref, file) => fileAtRef(root, ref, file) ?? null;
const readIfExists = (file) => (existsSync(file) ? readFileSync(file, 'utf8') : null);

export const loadProjects = (root) => {
  const dir = resolve(root, process.env.DIGI_SUBSET_DIR || 'out/runs/test-subset');
  mkdirSync(dir, { recursive: true });
  // One file per call: out/ is shared by the lanes, so a fixed name let a session read the graph another tree had just written.
  const file = resolve(dir, `graph-${process.pid}.json`);
  const done = spawnSync('node', ['tools/nx/nx.mjs', 'graph', `--file=${file}`], { cwd: root, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(`nx graph failed:\n${done.stderr || done.stdout}`);
  let nodes;
  try {
    nodes = JSON.parse(readFileSync(file, 'utf8')).graph.nodes;
  } finally {
    rmSync(file, { force: true });
  }
  return projectsOfNodes(nodes);
};

// The `{ project, target }` pairs a selection runs: its tests, the fixed gate projects `affected` selects (a named subset only), the basic device check
// set, the device runs of changed device files and the owned conformance tasks. `affected`: the tasks Nx reaches by a live reason (the cut of
// explain.mjs, `selection.reached`); the raw `nx affected` set stays in test-plans.mjs, which records it.
export const selectedPairs = (projects, selection, { base, gate = false }) => {
  const { tests, deviceFiles, reached: affected } = selection;
  // The merge gate (`--gate`) runs gate-smoke and gate-pins itself with the other targets; a named subset adds them when affected selects them.
  // `affected` is the reached set (the cut of explain.mjs), the one owner of "affected" here: the fixed projects read it too.
  const fixed = gate ? [] : affectedFixed(affected);
  // A change confined to the files of harness groups (`harnessGroups` in config/gate.json) is proved by the host contract of each group (Nx `affected` selects it by its own
  // inputs) and the group's device check, a target of `gate-device-check-basic` (two to four device runs of the primary device): the union of the checks when the change spans
  // two groups or a group file is imported by a group that its group names as a dependent. The one predicate is `groupOnly` of the ownership selection (device-owners.mjs
  // `groupImporters`): any other changed file, or a group file with an importer outside its group, keeps the full basic device check.
  const harnessOnly = selection.groupOnly === true;
  const groups = harnessOnly ? selection.groupNames : [];
  // A change to test code alone (`isTestCode`) adds the canary: the device check of the `harness` group, never the full basic device check. Its own unit and contract tests
  // and the device test files that changed prove the rest; the milestone full run is the net.
  const productFiles = selection.changed.filter((f) => !isTestCode(f) && !f.endsWith('.md'));
  const testCodeOnly = !harnessOnly && !productFiles.length && selection.changed.some(isTestCode);
  const checkSets = harnessOnly
    ? groups.map(groupDeviceCheck)
    : testCodeOnly
      ? [groupDeviceCheck(CANARY_GROUP)]
      : [DEVICE_CHECK_BASIC];
  // A check runs the device runs `affected` reaches, when it reaches one. A check that holds a changed file itself (a foundation of foundations.mjs, a file of
  // its group) runs all its device runs: their keys leave the file out, so the device runs replay from the cache unless something else changed them.
  const own = checkSets.filter((check) => ownReasons(selection.reasons, check).length);
  const reached = [
    ...new Set([
      ...checkSets.flatMap((check) => reachedBasicDeviceRuns(projects, affected, check)),
      ...own.flatMap((check) => basicDeviceRuns(projects, check)),
    ]),
  ];
  // An edit of device patch sets alone (every other changed file is named by no reason of a task Nx reaches) selects the basic device check device runs by the
  // same sets rule as other device runs; with any other change (an input, a project.json, a lockfile) Nx decides.
  const setFiles = selection.deviceSetFiles ?? [];
  const others = selection.changed.filter((f) => !setFiles.includes(f) && selection.inputs.has(f));
  const bySets = setFiles.length > 0 && !others.length;
  const basicBySets = bySets && deviceRunsOfSets(reached, selection.deviceSets ?? {}, projects).length > 0;
  // A change of documents alone adds none; test code adds only the canary (`testCodeOnly`), a harness group only its own check (`harnessOnly`).
  const product = harnessOnly || testCodeOnly || productFiles.length > 0;
  const basicCheck = base && product && reached.length && (own.length || !bySets || basicBySets) ? checkSets : [];
  // Why the basic device check joined, for selection.json: the files its own inputs hold, or `affected` selecting a device run.
  const basicWhy = own.length
    ? own.flatMap((check) =>
        ownReasons(selection.reasons, check).map((file) => ({ rule: 'basic-check', file, detail: 'foundation' })),
      )
    : [
        {
          rule: 'basic-check',
          detail: bySets ? 'patch sets' : harnessOnly ? `affected, harness group ${groups.join(' ')}` : 'affected',
        },
      ];
  // A changed device file runs every device run `affected` selects of that device; the conformance tasks are those of ownedConformance.
  // A changed device file runs every device run `affected` selects of that device; an edit of patch sets alone runs the device runs whose record declares one.
  const deviceRunsOf = [
    ...(deviceFiles.length ? deviceRunsOfDevices(deviceRuns(affected), deviceFiles) : []),
    ...deviceRunsOfSets(deviceRuns(affected), selection.deviceSets ?? {}, projects),
  ].filter((id, i, all) => all.indexOf(id) === i);
  // The breaking-path cells run on the primary device only (breakingConformance); a cell the change owns runs on every device.
  const owned = base ? ownedConformance(affected, projects, selection.changed) : [];
  const conformance = base
    ? [
        ...new Set([
          ...owned,
          ...(selection.abiBreaking && selection.policy
            ? breakingConformance(conformanceTasks(affected), owned, selection.policy)
            : selection.abiBreaking
              ? conformanceTasks(affected)
              : []),
        ]),
      ]
    : [];
  const idPair = (id) => ({ project: id.slice(0, id.indexOf(':')), target: id.slice(id.indexOf(':') + 1) });
  const chosen = [
    ...selectionPairs(tests, projects, [...fixed, ...basicCheck]),
    ...[...deviceRunsOf, ...conformance].map(idPair),
  ];
  const pairs = [...new Map(chosen.map((p) => [`${p.project}:${p.target}`, p])).values()];
  return {
    pairs,
    fixed,
    basicCheck,
    basicDeviceRuns: reached,
    basicWhy,
    conformance,
    deviceRuns: deviceRunsOf,
  };
};

// The ownership selection against `base` (the body of `--base`/`--gate`): `{ selection, primary }`. `gate`: ignore untracked files (the merge
// gate); `allDevices`: keep every device run (no primary-device narrowing). `names`: named projects that join as a union.
// `onUnreadable`: see gate-context.mjs.
export const baseSelection = (root, projects, { base, names = [], gate = false, allDevices = false, onUnreadable }) => {
  const head = process.env.DIGI_GATE_HEAD || undefined;
  const { files: changedAll, ignoredUntracked } = changedFiles(root, base, { untracked: !gate, head });
  if (ignoredUntracked)
    console.warn(
      `test:subset: ${ignoredUntracked} untracked file(s) ignored by the gate; a change to untracked inputs needs named targets`,
    );
  const importInputs = testImportInputs(root);
  const ctx = gateContext(root, base, { ...(head ? { head } : {}), projects, onUnreadable });
  const reasons = reasonsOf(explainOf(base));
  const selectable = changedAll;
  // The changed files that select nothing and why: `{ file, why }`, printed below and written to selection.json.
  const dropped = [];
  // The core objects are not tracked: the ones whose built bytes differ from the objects index at the base join the changed files, so a source
  // that feeds only objects selects tests when (and only when) an object it feeds changed (gate-context.mjs `changedObjects`).
  // Lazy: only a source that feeds objects asks, and the answer costs a read of every built object.
  let objectsDiffer;
  const differs = { has: (file) => (objectsDiffer ??= new Set([...selectable, ...ctx.changedObjects()])).has(file) };
  // A source file that feeds only committed objects, none of which differs from the base, selects none (explain.mjs; sound because
  // `objects-check` runs before this selection and the gate fails when an object changes during the run).
  const candidates = objectGateCandidates(selectable, isDocumentationFile);
  const gated = objectGated(candidates, fileFeeds(reasons, projects), differs);
  for (const { file, objects } of gated.unchanged)
    console.log(`${file}: feeds only committed objects, unchanged (${objects.length}): selects none`);
  for (const { file, objects } of gated.unchanged)
    dropped.push({ file, why: `feeds only committed objects, unchanged (${objects.length})` });
  const unchangedFeeds = new Set(gated.unchanged.map((u) => u.file));
  // A TypeScript source whose type-stripped output is the same at the base and the head (a type, a comment, formatting) moves no device test key
  // and no import closure's behaviour: it selects no device test (the strip is device-js.mjs, the one the keys hold).
  const sameJs = (file) => {
    if (!isStripped(file)) return false;
    const before = gitShow(root, base, file);
    const after = head ? gitShow(root, head, file) : readIfExists(resolve(root, file));
    return before !== null && after !== null && sameProgram(file, before, after);
  };
  const jsUnchanged = new Set(selectable.filter((f) => !unchangedFeeds.has(f) && sameJs(f)));
  for (const file of jsUnchanged) dropped.push({ file, why: 'type-stripped output unchanged' });
  // A Cargo.lock or Cargo.toml in a runtime area that only adds crates or dependencies (cargo-change decisions in lock-registry.mjs) selects no
  // area or owner: the new code reaches the image through source files that use it, and those select their own areas.
  const runtimeAreas = loadAreas();
  // Cargo's resolution of a workspace at the base and at the head, computed once per run (cargo-resolution.mjs).
  const resolutions = new Map();
  const resolutionsOf = (manifest) => {
    if (!resolutions.has(manifest))
      resolutions.set(manifest, [resolutionAt(root, base, manifest), resolutionAt(root, head ?? null, manifest)]);
    return resolutions.get(manifest);
  };
  const workspaceRoot = (file) => {
    let dir = dirname(file);
    for (;;) {
      const manifest = dir === '.' ? 'Cargo.toml' : `${dir}/Cargo.toml`;
      const at = (path) => (head ? gitShow(root, head, path) : readIfExists(resolve(root, path)));
      const text = at(manifest);
      // the nearest manifest that declares a workspace or keeps a lock of its own (a standalone crate)
      if (
        text !== null &&
        (/^\[workspace[\].]/m.test(text) || at(manifest.replace(/Cargo\.toml$/, 'Cargo.lock')) !== null)
      )
        return manifest;
      if (dir === '.') return null;
      dir = dirname(dir);
    }
  };
  const addsOnly = new Set(
    selectable.filter((f) => {
      const name = basename(f);
      if (name !== 'Cargo.lock' && name !== 'Cargo.toml') return false;
      if (classify(f, runtimeAreas)?.kind !== 'area') return false;
      if (name === 'Cargo.lock') {
        const before = gitShow(root, base, f);
        const after = head ? gitShow(root, head, f) : readIfExists(resolve(root, f));
        if (registryMoved(before, after)) return false;
      } else if (
        manifestSettingsMoved(gitShow(root, base, f), head ? gitShow(root, head, f) : readIfExists(resolve(root, f)))
      )
        return false;
      const manifest = workspaceRoot(f);
      if (manifest === null) return false;
      const [was, now] = resolutionsOf(manifest);
      return !resolutionMoved(was, now) && !(name === 'Cargo.toml' && gainedEdge(was, now, f));
    }),
  );
  for (const file of addsOnly) {
    console.log(
      `${file}: adds crates or dependencies only (Cargo resolves every existing crate as before): selects no device test`,
    );
    dropped.push({ file, why: 'adds crates or dependencies only' });
  }
  // A host-proven file (runtime-areas.json `hostProven`) selects no device test by any route: its host tests are its contract. It leaves the
  // owner and area selection here and the Nx build route below (`ignored`); the basic device check still runs.
  const hostProven = new Set(
    selectable.filter(
      (f) => !unchangedFeeds.has(f) && !jsUnchanged.has(f) && classify(f, runtimeAreas)?.kind === 'host-proven',
    ),
  );
  for (const file of hostProven) {
    console.log(`${file}: host-proven: selects no device test`);
    dropped.push({ file, why: 'host-proven: its host tests are its contract' });
  }
  const changed = selectable.filter(
    (f) => !unchangedFeeds.has(f) && !jsUnchanged.has(f) && !addsOnly.has(f) && !hostProven.has(f),
  );
  for (const file of changed.filter(isDocumentationFile)) dropped.push({ file, why: 'documentation' });
  // Runtime source files are decided by their area (runtime-areas.json); the rest by ownership.
  // The runtime-abi class of the change (abi-class.mjs): read once, and only when an area or a service rule asks.
  const [abiBase] = defaultGit(root, 'merge-base', base, head ?? 'HEAD');
  const abi = lazyAbi(root, abiBase ?? base, head);
  const area = areaSelection(projects, changed, undefined, abi);
  if (area.unclassified.length) {
    console.error(
      `test:subset: runtime file(s) in no area and not host-proven: ${area.unclassified.slice(0, 10).join(' ')}; add them to tools/nx/runtime-areas.json`,
    );
    process.exit(2);
  }
  const projectJsonOf = (file) => ({
    before: gitShow(root, base, file),
    after: head ? gitShow(root, head, file) : readIfExists(resolve(root, file)),
  });
  // The tasks Nx reaches by a live reason: the cut of explain.mjs (what the base already proves unchanged ends the walk).
  const reached = reachedTasks(reasons, projects, {
    differs,
    // addsOnly is sound here: the files that use an added crate or dependency stay changed and keep their builds reached.
    ignored: new Set([...unchangedFeeds, ...addsOnly, ...hostProven]),
    configChange: (file) => {
      const { before, after } = projectJsonOf(file);
      return projectJsonChange(before, after);
    },
  });
  const owned = ownershipSelection(projects, {
    changed: changed.filter((f) => !area.governed.has(f)),
    importsOf: (leafIds) => new Set(leafIds.flatMap((id) => [...closureInputs(reasons, id)])),
    importersOf: trackedImporters(root, importInputs),
    allChanged: changed,
    portUsers: ctx.portUsers,
    portWide: ctx.portWide,
    portEntries: ctx.portEntries,
    deviceOf: ctx.deviceOf,
    deviceSets: ctx.deviceSets,
    projectJsonOf,
    serviceClass: (name) => {
      const got = abi();
      return got.error ? undefined : got.services[name];
    },
  });
  // A changed port binding also selects the area of the platform module that declares it.
  const declaring = portAreaSelection(projects, owned.mapped);
  const named = namedSelection(names, projects);
  // The primary-device policy (primary-device.mjs): the ownership and area tests keep the device runs of the primary device, plus those of a
  // device whose port entries changed; named projects keep every device run.
  const policy = { primary: primaryDevice(root), extra: owned.deviceRunDevices, allDevices };
  const narrow = (list) => narrowToPrimary(list, policy);
  const selection = {
    ...owned,
    tests: mergeTests([...narrow([...area.tests, ...declaring.tests, ...owned.tests]), ...named.tests]),
    unknown: named.unknown,
    areaNotes: [...area.notes, ...declaring.notes, ...owned.serviceNotes],
    // A breaking class also runs the conformance cells Nx reaches (selectedPairs).
    abiBreaking: area.breaking || owned.breaking,
    areaGoverned: [...area.governed],
    policy,
    deviceFiles: owned.devices,
    changed,
    dropped,
    reached,
    inputs: reasonFiles(reasons),
    reasons,
  };
  return { selection, primary: policy };
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  // `--limit N` (the safety net's bounded run): only the first N device runs of the selection, the basic device check left out.
  const limitAt = args.indexOf('--limit');
  const limit = limitAt >= 0 ? Number(args[limitAt + 1]) : undefined;
  if (limitAt >= 0) {
    if (!(Number.isInteger(limit) && limit > 0)) {
      console.error('test:subset: --limit needs a positive number of device runs');
      process.exit(2);
    }
    args.splice(limitAt, 2);
  }
  // `--level NAME`: the gate level or tier that asked, for selection.json.
  const levelAt = args.indexOf('--level');
  const level = levelAt >= 0 ? args[levelAt + 1] : undefined;
  if (levelAt >= 0) args.splice(levelAt, 2);
  // `--reprove-from SHA` (the explain only): the head the device gate ran on; tasks whose key moved but nothing since SHA selects are reproved.
  // `--details FILE` (the gate on a quiet run): the narration goes to the file; `out` prints the results.
  const detailsAt = args.indexOf('--details');
  const details = detailsAt >= 0 ? args.splice(detailsAt, 2)[1] : undefined;
  const out = console.log;
  if (details) console.log = detailsWriter(details, out);
  const reproveAt = args.indexOf('--reprove-from');
  const reproveFrom = reproveAt >= 0 ? args[reproveAt + 1] : undefined;
  if (reproveAt >= 0) args.splice(reproveAt, 2);
  const checkTasks = args.includes('--check-tasks');
  const run = args.includes('--run') || checkTasks;
  const why = args.includes('--why');
  const gate = args.includes('--gate');
  const at = args.indexOf('--base');
  const base = at >= 0 ? args[at + 1] : gate ? (process.env.DIGI_GATE_BASE ?? 'origin/main') : undefined;
  const wide = args.includes('--wide');
  const allDevices = args.includes('--all-devices');
  const guardOnly = args.includes('--guard');
  const prebuild = args.includes('--prebuild');
  const excludeDeps = args.includes('--exclude-deps');
  const flags = [
    '--prebuild',
    '--exclude-deps',
    '--run',
    '--check-tasks',
    '--why',
    '--gate',
    '--wide',
    '--all-devices',
    '--guard',
    '--',
    '--base',
  ];
  const names = args.filter((a, i) => !flags.includes(a) && !(at >= 0 && i === at + 1));
  if ((!names.length && !base) || (at >= 0 && !base) || names.some((t) => t.startsWith('-'))) {
    console.error(
      'usage: mise run test:subset -- [<project...>] [--base REF] [--why] [--run] [--gate] [--wide] [--all-devices] [--guard]',
    );
    process.exit(2);
  }
  const root = resolve(fileURLToPath(import.meta.url), '../../..');
  const projects = loadProjects(root);
  let selection;
  let primary;
  if (base) {
    ({ selection, primary } = stopOnGateError(() => baseSelection(root, projects, { base, names, gate, allDevices })));
  } else
    selection = {
      ...namedSelection(names, projects),
      mapped: [],
      deviceFiles: [],
      changed: [],
      reached: new Set(),
      inputs: new Set(),
    };
  const { tests, unknown, mapped, deviceFiles } = selection;
  const problem = baseProblem({ base, changed: selection.changed, gate });
  // Test impact analysis in shadow mode (docs/plans/test-impact-analysis.md): computed beside the selection, printed and recorded, never acted on; a failure
  // never fails the gate but is printed on the tia line and kept in the record. Also for a selection of no device run (the map may name runs it misses).
  const shadowOf = (record, worktree = false, basic = []) =>
    runShadow({
      root,
      record,
      basic,
      worktree,
      log: (line) => (line.startsWith('tia (shadow) FAILED') ? out : console.log)(line),
      universe: projects.flatMap((p) =>
        p.targets.filter((t) => t.startsWith('test-device')).map((t) => `${p.name}:${t}`),
      ),
    });
  if (gate && base && !selection.changed.length) {
    if (!guardOnly && !prebuild) shadowOf({ deviceRuns: [] }, !run);
    out(`test:subset: no file changed since ${base}: no device tests to run.`);
    process.exit(0);
  }
  if (problem) {
    console.error(`test:subset: ${problem}`);
    process.exit(2);
  }
  if (unknown.length) {
    console.error(
      `test:subset: no device test belongs to the project ${unknown.join(' ')} (a name is an Nx project with device tests, or one that a test project names in implicitDependencies)`,
    );
    process.exit(2);
  }
  // The fan-out guard counts the selected device test files (those Nx reaches); `--guard` stops after it.
  const wideRun = base && !wide ? fanOut(reachedTests(tests, selection.reached ?? new Set())) : undefined;
  if (wideRun) {
    console.error(
      `test:subset: ${wideRun.count} device test files selected (limit ${wideRun.limit}). Changed files that select the most:\n` +
        wideRun.top.map((t) => `  ${t.file}: ${t.selects} files`).join('\n') +
        '\ntest:subset: narrow the change or its inputs, or pass --wide (mise run test:all -- --wide) to run them all.',
    );
    if (run || guardOnly) process.exit(2);
  }
  let picked = selectedPairs(projects, selection, { base, gate });
  const { fixed, basicCheck, conformance } = picked;
  const pairs = limit
    ? picked.pairs.filter((p) => p.project !== DEVICE_CHECK_BASIC.project).slice(0, limit)
    : picked.pairs;
  if (limit)
    console.log(
      `test:subset: --limit ${limit}: ${pairs.length} device runs of ${picked.pairs.length} selected, no basic device check`,
    );
  // Before anything starts: the calls below are smaller than the whole selection.
  if (guardOnly || (run && !prebuild && !checkTasks)) {
    const runs = withBasicDeviceRuns(pairs, picked.basicDeviceRuns).filter((p) => p.target.startsWith('test-device'));
    const refused = deviceGate(runs.length);
    if (refused) {
      console.error(`test:subset: ${refused}`);
      process.exit(2);
    }
  }
  if (guardOnly) process.exit(0);
  console.log(`test:subset: ${[...names, ...(base ? [`--base ${base}`] : [])].join(' ')}`);
  for (const note of selection.areaNotes ?? []) console.log(`  ${note}`);
  for (const { file, project } of mapped.slice(0, 20)) console.log(`  owner ${project} <- ${file}`);
  if (mapped.length > 20) console.log(`  owner: ${mapped.length - 20} more changed files`);
  for (const { file, why } of (selection.unowned ?? []).slice(0, 20))
    console.log(`  unowned ${file} (${why}): selects no test`);
  const docs = (selection.dropped ?? []).filter((d) => d.why === 'documentation').map((d) => d.file);
  if (docs.length)
    console.log(`  ${docs[0]}${docs.length > 1 ? ` and ${docs.length - 1} more` : ''}: documentation selects none`);
  for (const { file, project } of (selection.metadataOnly ?? []).slice(0, 20))
    console.log(`  metadata only ${project}: ${file} selects none (tags, modules under test or reasons changed)`);
  if (selection.groupOnly)
    for (const f of selection.harnessFiles ?? [])
      console.log(
        `  harness group ${harnessGroupOf(f)}: ${f} is proved by the contract and the device check of its group${selection.groupNames.length > 1 ? ` (groups ${selection.groupNames.join(' ')})` : ''}`,
      );
  for (const { file, leaks } of selection.groupLeaks ?? [])
    console.warn(
      `  harness group file ${file}: imported outside its group (${leaks.slice(0, 3).join(' ')}${leaks.length > 3 ? ` and ${leaks.length - 3} more` : ''}), today's rules apply`,
    );
  for (const { file, project } of (selection.quiet ?? []).slice(0, 20))
    console.log(`  no test names ${project}: ${file} selects none (basicCheck and the full tier cover it)`);
  if (primary && !primary.allDevices)
    console.log(
      `  primary device ${primary.primary}: other device runs run for tests of other devices, everyDevice records${primary.extra.length ? `, and ${primary.extra.join(' ')} (port entries changed)` : ''}; --all-devices runs every device run`,
    );
  if (deviceFiles.length) console.log(`  device files: every affected device run of ${deviceFiles.join(' ')}`);
  for (const [dev, sets] of Object.entries(selection.deviceSets ?? {}))
    console.log(
      `  device patch sets: ${dev} ${sets.join(' ') || '(none changed)'}: the device runs whose record declares them`,
    );
  if (base)
    console.log(
      `  conformance: ${conformance.length ? conformance.map((id) => id.split(':')[0]).join(' ') : 'none selected'}`,
    );
  for (const t of tests) {
    console.log(`  ${t.project} ${t.file}: ${t.targets.join(' ')}`);
    if (why) console.log(`    why: ${whyText(t)}`);
  }
  if (!gate)
    for (const f of FIXED)
      console.log(fixed.includes(f) ? `  ${f.project}: ${f.target}` : `  ${f.project}: not affected`);
  if (base)
    console.log(
      basicCheck.length
        ? `  ${DEVICE_CHECK_BASIC.project}: ${basicCheck.map((c) => c.target).join(' ')} (${picked.basicDeviceRuns.length} device runs)`
        : `  ${DEVICE_CHECK_BASIC.project}: not selected (no device input changed)`,
    );
  const skipped = base
    ? skippedDeviceRuns(selection.reached, pairs, picked.basicDeviceRuns, {
        tests: selection.tests,
        primary: primary?.primary,
      })
    : [];
  if (base) {
    console.log(
      skipped.length
        ? `test:subset: skipped, selected by affected and left to the full tier (mise run test:all -- --all-affected or test:full): ${skipText(skipped.map((s) => s.id))}`
        : 'test:subset: skipped: no affected device run left out',
    );
  }
  // The record of what was selected and skipped: in the gate run's trace dir (the gate sets DIGI_TRACE_DIR for the device command), or a dir of its own for a direct `--gate --run`.
  const recordTo = run && !prebuild && base ? recordDir({ env: process.env, gate, root }) : undefined;
  if (recordTo)
    try {
      const record = selectionRecord({
        meta: runMeta(root, { base, level, wide, allDevices }),
        selection,
        picked,
        ran: ranDeviceRuns(pairs, picked.basicDeviceRuns),
        basicDeviceRuns: picked.basicDeviceRuns,
        skipped,
      });
      record.tia = shadowOf(record, false, picked.basicDeviceRuns);
      writeSelection(recordTo, record);
    } catch (e) {
      out(`selection record not written: ${e.message}`);
    }
  if (details && base && !prebuild) {
    const count = withBasicDeviceRuns(pairs, picked.basicDeviceRuns).length;
    const list = recordTo ? `; list in ${relative(root, resolve(recordTo, 'selection.json'))}` : '';
    out(
      `test:subset: selected ${count} device runs and conformance tasks (${picked.basicDeviceRuns.length} basic device check)${list}`,
    );
    out(`test:subset: skipped: ${skipped.length} affected device runs and conformance tasks left to the full tier`);
  }
  // The plan (no --run) shows the same line for the working tree against the last map's commit.
  if (gate && base && !run && !prebuild)
    shadowOf(
      selectionRecord({
        meta: runMeta(root, { base, level, wide, allDevices }),
        selection,
        picked,
        ran: ranDeviceRuns(pairs, picked.basicDeviceRuns),
        basicDeviceRuns: picked.basicDeviceRuns,
        skipped,
      }),
      true,
      picked.basicDeviceRuns,
    );
  const m = modeSummary(tests);
  console.log(
    `test:subset: ${m.count.sharc} coupled and ${m.count.zero} zero-DSP tasks; core budget ${m.cores}, ${m.slots} slots: ` +
      `${m.once.sharc} coupled and ${m.once.zero} zero-DSP start at once`,
  );
  // The explain also reports the cache status of each selected task on this head and estimates the reruns from the Nx task history.
  if (!run) {
    const ids = withBasicDeviceRuns(pairs, picked.basicDeviceRuns).map((p) => `${p.project}:${p.target}`);
    const hashed = ids.length
      ? spawnSync('node', ['tools/nx/task-hash.mjs', '--tasks', ids.join(',')], {
          cwd: root,
          encoding: 'utf8',
          maxBuffer: 1 << 26,
        })
      : { status: 0, stdout: '{}' };
    let toRun = ids;
    const hashes = hashed.status === 0 ? parseHashes(hashed.stdout) : null;
    if (hashes) {
      // The local cache directory as Nx resolves it; unresolved, the local status is unknown (never a rerun by default).
      const dir = localCacheDir(root);
      const local = (h) => (dir ? existsSync(resolve(dir, h)) : undefined);
      const missingLocal = Object.values(hashes).filter((h) => h && local(h) !== true);
      // The shared remote cache, read-only; none configured or answering reads as empty (remote-cache.mjs exec sets no variables then).
      const probe = spawnSync(
        'node',
        [
          'tools/nx/remote-cache.mjs',
          'exec',
          '--access',
          'ro',
          '--no-start',
          '--patient',
          '--',
          'node',
          'tools/nx/cache-probe.mjs',
        ],
        { cwd: root, encoding: 'utf8', input: missingLocal.join('\n') },
      );
      const answers = new Map(
        (probe.stdout ?? '')
          .split('\n')
          .map((l) => l.split(' '))
          .filter(([kind, h]) => h && (kind === 'hit' || kind === 'miss'))
          .map(([kind, h]) => [h, kind === 'hit']),
      );
      // A server that did not answer at all leaves the remote empty; one that answered in part leaves the rest unknown.
      const remoteDown = (probe.stderr ?? '').includes('not answering') || probe.status !== 0;
      if (probe.stderr?.trim()) console.log(probe.stderr.trim());
      if (!dir)
        console.log('test:subset: local cache directory not resolved (nx.json unreadable); local status unknown');
      const status = statusOf(ids, hashes, (h) => {
        const here = local(h);
        if (here === true) return true;
        if (answers.get(h) === true) return true;
        if (here === undefined) return undefined;
        return answers.has(h) || remoteDown ? false : undefined;
      });
      if (reproveFrom) {
        const unread = [];
        const onUnreadable = (devices, stop) => unread.push({ devices, stop });
        const since = stopOnGateError(() =>
          baseSelection(root, projects, { base: reproveFrom, gate: true, onUnreadable }),
        );
        const sincePicked = selectedPairs(projects, since.selection, { base: reproveFrom, gate: true });
        const sinceFiles = changedFiles(root, reproveFrom, { untracked: false }).files;
        let maps = { before: {}, after: {} };
        if (sinceFiles.some(isBuilderFile))
          try {
            const blobs = (rev) =>
              Object.fromEntries(Object.entries(objectsIndex(root, rev).objects).map(([p, e]) => [p, e.object_blob]));
            maps = {
              // the branch's own builder change since the gate: its commits outside main, which no index holds
              ownBuilder: defaultGit(
                root,
                'log',
                '--format=',
                '--name-only',
                `${reproveFrom}..HEAD`,
                '^origin/main',
              ).some(isBuilderFile),
              // main against main: the gated head is a branch commit with no index of its own
              before: blobs(defaultGit(root, 'merge-base', reproveFrom, 'origin/main')[0]),
              after: blobs(),
            };
          } catch (e) {
            maps = { unreadable: String(e.message).split('\n')[0] };
          }
        const builder = builderMoved({
          files: sinceFiles,
          ...maps,
        });
        if (builder) console.log(`test:subset: re-proof waives nothing: ${builder}`);
        const moved = new Set(ids.filter((id) => status[id] === 'rerun'));
        const devices = [...new Set(unread.flatMap((u) => u.devices))];
        const forced = unreadableTasks({ tasks: ids, devices, all: DEVICES });
        const count = forced.filter((id) => moved.has(id)).length;
        if (unread.length) console.log(unreadableLine({ devices, all: DEVICES, count, stop: unread[0].stop }));
        const split = splitReprove({
          tasks: ids,
          moved,
          unknown: new Set(ids.filter((id) => status[id] === 'unknown')),
          selectedSince: new Set(
            builder
              ? ids
              : [
                  ...forced,
                  ...withBasicDeviceRuns(sincePicked.pairs, sincePicked.basicDeviceRuns).map(
                    (p) => `${p.project}:${p.target}`,
                  ),
                ],
          ),
          unkeyed: new Set(ids.filter((id) => !hashes[id])),
        });
        for (const id of split.proven) delete status[id];
        const sha = spawnSync('git', ['rev-parse', '--short', reproveFrom], {
          cwd: root,
          encoding: 'utf8',
        }).stdout.trim();
        for (const line of provenLines(split.proven, sha, why)) console.log(line);
      }
      console.log(cacheLines(status).join('\n'));
      toRun = reruns(status);
    } else console.log('test:subset: cache status unknown (task keys failed or not JSON); estimating every task');
    console.log(
      (() => {
        const runs = readRunsFrom(process.env.NX_WORKSPACE_DATA_DIRECTORY || resolve(root, '.nx/workspace-data'));
        return estimateLines(toRun, medians(runs), m.slots, wallShare(runs)).join('\n');
      })(),
    );
  }
  // The rig preflight (rig-preflight.mjs): what a selected device run needs and lacks is known without booting; --run stops here, the explain prints it.
  const rig = preflight(
    pairs.map((p) => `${p.project}:${p.target}`),
    configsOf(projects),
    workspaceFacts(root, projects),
  );
  console.log(`test:subset: rig preflight: ${rig.deviceRuns.length} device runs, ${rig.problems.length} problems`);
  for (const p of rig.problems) out(`  ${problemLine(p)}`);
  if (run && !prebuild && rig.problems.length) {
    console.error('test:subset: rig preflight failed: no device work started');
    process.exit(1);
  }
  if (!pairs.length) {
    console.log('test:subset: nothing to run');
    process.exit(0);
  }
  let calls = invocations(pairs, projects);
  if (prebuild) {
    // The dependency closure of the selection, built in one go (`--run`) so the overlapped host chain and device chain share finished
    // outputs instead of both building them (the device run keeps them in its graph and restores them from cache).
    const ids = [];
    calls.forEach((c, i) => {
      const file = resolve(
        root,
        process.env.DIGI_SUBSET_DIR || 'out/runs/test-subset',
        `prebuild-${process.pid}-${i}.json`,
      );
      const done = spawnSync('node', ['tools/nx/nx.mjs', ...c, `--graph=${file}`], { cwd: root, encoding: 'utf8' });
      if (done.status !== 0) {
        console.error(`test:subset: nx graph of the selection failed:\n${done.stderr || done.stdout}`);
        process.exit(1);
      }
      ids.push(...Object.keys(JSON.parse(readFileSync(file, 'utf8')).tasks?.tasks ?? {}));
      rmSync(file, { force: true });
    });
    const deps = prebuildPairs(ids, [...pairs, ...withBasicDeviceRuns(pairs, picked.basicDeviceRuns)], projects);
    calls = invocations(deps, projects);
    console.log(`test:subset: prebuild: ${deps.length} dependency tasks of the selection in ${calls.length} Nx runs`);
    if (!deps.length) process.exit(0);
  } else {
    // The selection `calls` must run, and nothing else: the task list of the calls (dependencies excluded) is compared with it before
    // any device work starts (a shared target name matching an unselected project would run its tests too).
    const ran = withBasicDeviceRuns(pairs, picked.basicDeviceRuns);
    const own = invocations(ran, projects);
    if (run) {
      const ids = [];
      own.forEach((c, i) => {
        const file = resolve(
          root,
          process.env.DIGI_SUBSET_DIR || 'out/runs/test-subset',
          `tasks-${process.pid}-${i}.json`,
        );
        const done = spawnSync('node', ['tools/nx/nx.mjs', ...c, '--excludeTaskDependencies', `--graph=${file}`], {
          cwd: root,
          encoding: 'utf8',
        });
        if (done.status !== 0) {
          console.error(`test:subset: nx graph of the selection failed:\n${done.stderr || done.stdout}`);
          process.exit(1);
        }
        ids.push(...Object.keys(JSON.parse(readFileSync(file, 'utf8')).tasks?.tasks ?? {}));
        rmSync(file, { force: true });
      });
      const problems = taskListProblems(ids, ran);
      if (problems.extra.length || problems.missing.length) {
        console.error(
          `test:subset: the Nx task list differs from the selection: ${problems.extra.length} extra (${problems.extra.slice(0, 5).join(', ')}), ` +
            `${problems.missing.length} missing (${problems.missing.slice(0, 5).join(', ')}); no device work started`,
        );
        process.exit(1);
      }
      if (checkTasks) {
        console.log(`test:subset: the Nx task list matches the selection: ${ids.length} tasks, ${ran.length} selected`);
        process.exit(0);
      }
    }
    calls = withParallel(
      excludeDeps ? excludingDependencies(own) : own,
      deviceParallel(emulatorBudget(workCores(), process.env.DIGI_BUDGET)),
    );
  }
  for (const c of calls) console.log(`test:subset: pnpm nx:pilot ${c.join(' ')}`);
  if (!run) process.exit(0);
  // A direct gate run keeps its trace in the dir of its record, as the gate does (Nx's task profile and the emulator slot waits): the gate history reads the record with the
  // run's task times, and a record without them would count the run and none of its minutes. NX_PROFILE is joined to the cwd by Nx, so it is passed relative.
  const env = { ...process.env };
  if (recordTo && !env.DIGI_TRACE_DIR) {
    env.NX_PROFILE = relative(root, resolve(recordTo, 'nx-profile.json'));
    env.DIGI_TRACE_DIR = recordTo;
  }
  // Every call runs; the first failure's status is the exit, so one failure does not hide the others.
  let failed = 0;
  for (const c of calls) {
    const done = spawnSync(
      'node',
      [
        'tools/nx/remote-cache.mjs',
        'exec',
        '--access',
        'rw',
        '--',
        'pnpm',
        'nx:pilot',
        ...c,
        '--output-style=static-failures-only',
      ],
      { cwd: root, stdio: 'inherit', env },
    );
    if (done.status !== 0) failed ||= done.status ?? 1;
  }
  process.exit(failed);
}
