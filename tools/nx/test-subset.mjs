// `mise run test:subset -- [<project...>] [--base REF] [--why] [--run] [--prebuild] [--exclude-deps] [--gate]`: device tests as Nx leaf targets.
// Without --run it prints them and how many start at once by DSP mode; with --run it runs them through `pnpm nx:pilot run-many`
// (DIGI_EMU_SLOTS and the other emulator settings pass through the environment).
// A named project selects its own device tests and the tests of every project that names it in `implicitDependencies`.
// `--base REF` (and `--gate`, against DIGI_GATE_BASE, else origin/main, as gate.mjs) adds what the changed files select by their folder
// (tools/nx/device-selection.mjs, docs/TESTING.md "Device test selection by ownership"): device tests, the basic device check
// gate-device-check-basic and conformance tasks. `--why` adds the rules and changed files of each selection.
import { detailsWriter } from './failures.mjs';
import { spawnSync } from 'node:child_process';
import { deviceGate } from './device-ready.mjs';
import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { configsOf, preflight, problemLine, workspaceFacts } from './rig-preflight.mjs';
import { deviceParallel, emulatorBudget, startAtOnce, workCores } from './resources.mjs';
import { loadAreas } from './runtime-areas.mjs';
import { primaryDevice } from './primary-device.mjs';
import { estimateLines, medians, wallShare } from './estimate.mjs';
import { readRunsFrom } from './gate-history/database.mjs';
import { cacheLines, localCacheDir, parseHashes, reruns, statusOf } from './cache-status.mjs';
import { builderMoved, isBuilderFile, provenLines, splitReprove } from './reprove.mjs';
import { objectsIndex } from './objects-index.mjs';
import { FAN_OUT_LIMIT, leavesOf, SHARED_GLOBS } from './device-owners.mjs';
import { selectDeviceTests } from './device-selection.mjs';
import { projectsOfNodes } from './project-graph.mjs';
import { recordDir, runMeta, selectionRecord, writeSelection } from './selection-record.mjs';
import { runShadow } from './tia/shadow.ts';

// The fixed cross-service basic device check of the gate (tools/gate/device-check-basic, docs/TESTING.md "Basic device check").
export const DEVICE_CHECK_BASIC = { project: 'gate-device-check-basic', target: 'device' };
// FAN_OUT_LIMIT (device-owners.mjs): the most device test files one gate run selects before it asks for `--wide`. A shared input (a
// toolchain pin, a build recipe) can select every device test; a run that wide is a decision, not an accident.

// The union of test lists by project and file; a test several rules chose keeps its first record and gains the reasons of the others.
export const mergeTests = (tests) => {
  const byKey = new Map();
  for (const t of tests) {
    const k = `${t.project}:${t.file}`;
    const had = byKey.get(k);
    byKey.set(
      k,
      had ? { ...had, targets: [...new Set([...had.targets, ...t.targets])], why: [...had.why, ...t.why] } : t,
    );
  }
  return [...byKey.values()];
};

// The fan-out decision: `{ count, limit, top }` when the selected device test files exceed `limit`, else undefined. `top` lists the
// changed files that selected the most files, `[{ file, selects }]`, largest first (at most `shown`).
export const fanOut = (tests, limit = FAN_OUT_LIMIT, shown = 5) => {
  if (tests.length <= limit) return undefined;
  // A test selected by a name and no changed file counts for that name.
  const per = new Map();
  for (const t of tests) {
    const by = [...new Set((t.why ?? []).map((w) => w.file ?? `named ${w.detail}`))];
    for (const file of by) per.set(file, (per.get(file) ?? 0) + 1);
  }
  const top = [...per]
    .map(([file, selects]) => ({ file, selects }))
    .toSorted((a, b) => b.selects - a.selects || a.file.localeCompare(b.file));
  return { count: tests.length, limit, top: top.slice(0, shown) };
};

// `projects`: [{ name, root, modules under test, targets: string[], metadata }] (the nodes of the Nx project graph).
// The device tests of the named projects: a project's own records and the records of every project that names it in
// `implicitDependencies`. Returns { tests: [{ project, file, why, dsp, targets }], unknown } where `targets` are the leaf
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
          why: via.map((detail) => ({ rule: 'named', detail })),
          dsp: rec.dsp ?? 'zero',
          targets: leaves,
        });
      }
  }
  return { tests, unknown: names.filter((n) => !found.has(n)) };
};

// The `--why` line of a selection: the rules and changed files (or the given project names).
export const whyText = (why) => {
  const all = [...new Set(why.map((w) => `${w.rule} ${w.file ?? w.detail}`))];
  return [...all.slice(0, 3), ...(all.length > 3 ? [`${all.length - 3} more`] : [])].join(', ');
};

// The tasks of a selection by DSP mode, and how many start at once with the machine's core budget and slots.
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

// The `{ project, target }` pairs of the selected tests.
export const selectionPairs = (tests) =>
  tests.flatMap((t) => t.targets.map((target) => ({ project: t.project, target })));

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

// The ids of the device runs a selection runs: `chosen`'s `{ project, target }` pairs, the basic device check pair standing for its device runs.
export const ranDeviceRuns = (chosen, basicCheck = []) =>
  new Set(
    chosen.flatMap((p) => (p.project === DEVICE_CHECK_BASIC.project ? basicCheck : [`${p.project}:${p.target}`])),
  );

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

// The `{ project, target }` pairs a selection runs: its tests, the basic device check and the conformance tasks.
export const selectedPairs = (projects, { tests, basic = [], conformance = [] }) => {
  const basicCheck = basic.length ? [DEVICE_CHECK_BASIC] : [];
  const chosen = [
    ...selectionPairs(tests),
    ...basicCheck,
    ...conformance.map(({ id }) => ({
      project: id.slice(0, id.lastIndexOf(':')),
      target: id.slice(id.lastIndexOf(':') + 1),
    })),
  ];
  const pairs = [...new Map(chosen.map((p) => [`${p.project}:${p.target}`, p])).values()];
  const runs = basic.length ? basicDeviceRuns(projects) : [];
  return { pairs, basicCheck, basicDeviceRuns: runs, basicWhy: basic, conformance };
};

// The selection against `base` (the body of `--base`/`--gate`): `{ selection, primary }`. `gate`: ignore untracked files (the merge
// gate); `allDevices`: keep every device run (no primary-device narrowing). `names`: named projects that join as a union.
export const baseSelection = (root, projects, { base, names = [], gate = false, allDevices = false }) => {
  const head = process.env.DIGI_GATE_HEAD || undefined;
  const { files: changed, ignoredUntracked } = changedFiles(root, base, { untracked: !gate, head, renames: false });
  if (ignoredUntracked)
    console.warn(
      `test:subset: ${ignoredUntracked} untracked file(s) ignored by the gate; a change to untracked inputs needs named targets`,
    );
  const policy = { primary: primaryDevice(root), allDevices };
  const picked = selectDeviceTests({
    projects,
    changed,
    areas: loadAreas(),
    shared: SHARED_GLOBS,
    ...policy,
  });
  const named = namedSelection(names, projects);
  const selection = {
    ...picked,
    tests: mergeTests([...picked.tests, ...named.tests]),
    unknown: named.unknown,
    changed,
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
  if (base) ({ selection, primary } = baseSelection(root, projects, { base, names, gate, allDevices }));
  else selection = { ...namedSelection(names, projects), changed: [] };
  const { tests, unknown } = selection;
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
  // The fan-out guard counts the selected device test files; `--guard` stops after it.
  const wideRun = base && !wide ? fanOut(tests) : undefined;
  if (wideRun) {
    console.error(
      `test:subset: ${wideRun.count} device test files selected (limit ${wideRun.limit}). Changed files that select the most:\n` +
        wideRun.top.map((t) => `  ${t.file}: ${t.selects} files`).join('\n') +
        '\ntest:subset: narrow the change or its inputs, or pass --wide (mise run test:all -- --wide) to run them all.',
    );
    if (run || guardOnly) process.exit(2);
  }
  const picked = selectedPairs(projects, selection);
  const { basicCheck, conformance } = picked;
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
  if (primary && !primary.allDevices)
    console.log(
      `  primary device ${primary.primary}: other device runs run for changed test files, tests of other devices and everyDevice records; --all-devices runs every device run`,
    );
  if (base)
    console.log(
      `  conformance: ${conformance.length ? conformance.map((c) => c.id.split(':')[0]).join(' ') : 'none selected'}`,
    );
  if (why) for (const c of conformance) console.log(`    why: ${whyText(c.why)}`);
  for (const t of tests) {
    console.log(`  ${t.project} ${t.file}: ${t.targets.join(' ')}`);
    if (why) console.log(`    why: ${whyText(t.why)}`);
  }
  if (base)
    console.log(
      basicCheck.length
        ? `  ${DEVICE_CHECK_BASIC.project}: ${basicCheck.map((c) => c.target).join(' ')} (${picked.basicDeviceRuns.length} device runs)`
        : `  ${DEVICE_CHECK_BASIC.project}: not selected (no shared product code changed)`,
    );
  if (why && basicCheck.length) console.log(`    why: ${whyText(picked.basicWhy)}`);
  // The record of what was selected: in the gate run's trace dir (the gate sets DIGI_TRACE_DIR for the device command), or a dir of its own for a direct `--gate --run`.
  const record = () =>
    selectionRecord({
      meta: runMeta(root, { base, level, wide, allDevices }),
      selection,
      picked,
      ran: ranDeviceRuns(pairs, picked.basicDeviceRuns),
    });
  const recordTo = run && !prebuild && base ? recordDir({ env: process.env, gate, root }) : undefined;
  if (recordTo)
    try {
      const written = record();
      written.tia = shadowOf(written, false, picked.basicDeviceRuns);
      writeSelection(recordTo, written);
    } catch (e) {
      out(`selection record not written: ${e.message}`);
    }
  if (details && base && !prebuild) {
    const count = withBasicDeviceRuns(pairs, picked.basicDeviceRuns).length;
    const list = recordTo ? `; list in ${relative(root, resolve(recordTo, 'selection.json'))}` : '';
    out(
      `test:subset: selected ${count} device runs and conformance tasks (${picked.basicDeviceRuns.length} basic device check)${list}`,
    );
  }
  // The plan (no --run) shows the same line for the working tree against the last map's commit.
  if (gate && base && !run && !prebuild) shadowOf(record(), true, picked.basicDeviceRuns);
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
        const since = baseSelection(root, projects, { base: reproveFrom, gate: true });
        const sincePicked = selectedPairs(projects, since.selection);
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
        const split = splitReprove({
          tasks: ids,
          moved: new Set(ids.filter((id) => status[id] === 'rerun')),
          unknown: new Set(ids.filter((id) => status[id] === 'unknown')),
          selectedSince: new Set(
            builder
              ? ids
              : withBasicDeviceRuns(sincePicked.pairs, sincePicked.basicDeviceRuns).map(
                  (p) => `${p.project}:${p.target}`,
                ),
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
