// The test gate (docs/TESTING.md "Nx gate"), read from top to bottom: the levels, the arguments, how one command runs, and the run.
// Scheduling policy only: native Nx still owns task dependencies and cache inputs.
//   node tools/nx/gate.mjs --level all|test|changed|integration|e2e | --tier full
//     [--explain] [--shard N/M [--durations FILE]] [--wide] [--all-devices] [--with-ci] [other nx flags]
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CI_CHECKS, ciSplit } from './ci-coverage.mjs';
import { ciGap, deviceGate, factsOf } from './device-ready.mjs';
import { closingLines, detailsWriter, NARRATION, newTally, PASSED_TASK_LINE, tallyLine } from './failures.mjs';
import { readAuditComparison, readAuditMode, readAuditRecording } from './gate-read-audit.mjs';
import { changedFiles, DEVICE_CHECK_BASIC, fanOut, invocations, loadProjects, selectTasks } from './gate-selection.mjs';
import { HeavyPlace } from './heavy-place.mjs';
import { parseGraph } from './heavy-tasks.mjs';
import { diffArgs } from './lock-touched.mjs';
import { changedObjects, objectChangeMessage, objectState } from './object-state.mjs';
import { deviceParallel, emulatorBudget, workCores } from './resources.mjs';
import { configsOf, preflight, problemLine, workspaceFacts } from './rig-preflight.mjs';
import { parseShard } from './shard.mjs';
import { planShard, readDurations } from './shard-plan.mjs';
import { gateTestTargets, levelNameOf } from './test-levels.mjs';

const words = (text) => text.split(' ');
// The merge gate: the builds and checks that have no level, then every test target of test-levels.mjs that has a level and no
// `gate` reason. (`rust-tests` has no table entry: its level depends on the crate.)
const MERGE_TARGETS = words(
  'lint fmt-check rust-fmt rust-clippy typecheck check build:ui rust-tests port-verify pack device-images python-checks',
).concat(gateTestTargets());
// What `changed` names: the static checks, the quick tests and the repo checks.
const QUICK = words(
  'lint fmt-check rust-fmt rust-clippy typecheck check test-host python-checks objects-check catalog-check repo-check',
);
const STATIC_CHECKS = QUICK.filter((t) => !levelNameOf('', t) && t !== 'test-host');
const OF_LEVEL = (level) => MERGE_TARGETS.filter((t) => levelNameOf('', t) === level);
// rust-tests (level test) runs as a second command: the cached crates, marked `rust-cached` in tools/nx/cargo.mjs.
const TEST = {
  targets: [...STATIC_CHECKS, ...OF_LEVEL('test').filter((t) => t !== 'rust-tests')],
  cachedRustTests: true,
};

// The levels (docs/TESTING.md "Levels"). `ownedDevice`: the e2e targets do not go to `nx affected`: the
// device tests, suites, conformance and the basic device check are selected by folder (gate-selection.mjs).
export const LEVELS = {
  all: { targets: MERGE_TARGETS, ownedDevice: true },
  test: TEST,
  // Of the affected quick tests, those of the changed folders (local-tests.mjs).
  changed: { ...TEST, byFolder: true },
  integration: { targets: OF_LEVEL('integration') },
  e2e: { targets: OF_LEVEL('e2e'), ownedDevice: true },
  // Every gate target on every project plus the tier sweeps, never replayed from the cache.
  full: {
    targets: MERGE_TARGETS.filter((t) => !['test-conformance', 'test-dsp-conformance', 'stock'].includes(t)).concat(
      words('test-conformance-all-modules test-dsp-conformance-all-modules stock-all-modules'),
      words('test-device-full tier-sweep dt2-tier-sweep'),
    ),
    runMany: true,
    flags: ['--skip-nx-cache'],
    env: { DIGIKIT_TIER: 'full' },
  },
};
// The root project's lint, with the repo-wide checks it depends on. `workspace` owns only the files no project owns, so a change
// inside projects never makes it affected: every level that lints runs it, and the gate covers CI's `mise run test`.
const WORKSPACE_LINT = ['run', 'workspace:lint'];

/** The `nx` arguments of a command; one without `targets` is raw (local-tests.mjs). A shard names its `projects`, with no diff. */
const nxArgs = ({ verb, diff = [], targets, flags = [], projects }) =>
  targets
    ? [
        verb,
        ...(projects ? [] : diff),
        '-t',
        targets.join(','),
        ...flags,
        ...(projects ? ['-p', projects.join(',')] : []),
      ]
    : [verb, ...flags];

// --- the arguments ---

function options(argv) {
  let args = [...argv];
  const value = (name) => {
    let found;
    for (let i = 0; i < args.length;) {
      const inline = args[i].startsWith(`${name}=`);
      if (!inline && args[i] !== name) i++;
      else found = inline ? args.splice(i, 1)[0].slice(name.length + 1) : args.splice(i, 2)[1];
    }
    return found; // the last one wins, so `mise run test:plan -- --level test` overrides the task's own
  };
  const has = (name) => {
    const found = args.includes(name);
    args = args.filter((a) => a !== name);
    return found;
  };
  const level = value('--tier') ?? value('--level');
  const shard = value('--shard') ?? process.env.DIGI_GATE_SHARD;
  const durations = value('--durations') ?? process.env.DIGI_GATE_DURATIONS;
  const wide = has('--wide');
  const allDevices = has('--all-devices');
  const withCi = level === 'integration' && has('--with-ci'); // also what CI runs
  const everyE2e = level === 'e2e' && has('--all'); // every e2e target on every project, without `affected`
  if (!LEVELS[level]) fail(`unknown level ${level}`);
  const tier = everyE2e ? { ...LEVELS.e2e, ownedDevice: false, runMany: true } : LEVELS[level];
  // The gate selects by the diff: named tasks or projects would be ignored, and other tasks than the named ones would run.
  const named = args.find(
    (a) => /^(run|run-many|affected)$|^[\w@/.-]+:[\w:.-]+$/.test(a) || /^(-p|--projects)\b/.test(a),
  );
  if (named && !tier.runMany)
    fail(`'${named}' is not honoured here; run named tasks with node tools/nx/nx.mjs run-many`);
  const explain = args.some((a) => a === '--explain' || a.startsWith('--explain='));
  return { level, tier, shard, durations, wide, allDevices, withCi, explain, flags: args };
}

function fail(message, status = 2) {
  console.error(`gate: ${message}`);
  process.exit(status);
}

// --- one command ---

// Every command runs in its own process group, so one signal reaches a command and what it started (Nx, the emulators).
const groups = new Set();
let stopping = false;
let drained;
const stopAll = (signal) => {
  for (const pid of groups) {
    try {
      process.kill(-pid, signal);
    } catch {
      /* the group is already gone */
    }
  }
};

/** A SIGINT or SIGTERM to the gate stops every command, waits for them (SIGKILL after `grace` ms), frees the heavy-run `place`
 * and exits 128 + the signal. */
export function installShutdown({ grace = 20000, place } = {}) {
  for (const [name, number] of Object.entries({ SIGINT: 2, SIGTERM: 15 }))
    process.on(name, () => {
      if (stopping) return;
      stopping = true;
      const exit = () => process.exit(128 + number);
      drained = () => {
        const freed = place?.release();
        if (freed) freed.then(exit);
        else exit();
      };
      stopAll(name);
      place?.abandon(); // a wait for the place ends now, not when the commands have
      if (!groups.size) drained();
      setTimeout(() => (stopAll('SIGKILL'), drained()), grace);
    });
  process.on('exit', () => (stopAll('SIGKILL'), place?.abandon())); // a throw leaves no command and no wait
}

/** Runs a command to its end and gives its exit status. A `tag` prefixes each output line, so two commands at once stay readable. */
export function spawnTagged(file, args, env, tag, { onLine, hideTicks, divert } = {}) {
  const prefix = tag ? `[${tag}] ` : '';
  const shown = (l) => !(hideTicks && PASSED_TASK_LINE.test(l)) && !divert?.(prefix + l);
  return new Promise((done, failed) => {
    if (stopping) return done(143);
    const piped = Boolean(tag) || hideTicks;
    const child = spawn(file, args, {
      stdio: piped ? ['inherit', 'pipe', 'pipe'] : 'inherit',
      env,
      detached: true,
    });
    const forget = () => {
      groups.delete(child.pid);
      if (!groups.size) drained?.();
    };
    if (child.pid) groups.add(child.pid);
    child.on('error', (error) => (forget(), failed(error)));
    for (const [from, to] of piped
      ? [
          [child.stdout, process.stdout],
          [child.stderr, process.stderr],
        ]
      : []) {
      let rest = '';
      const write = (lines) => {
        if (onLine) lines.forEach(onLine);
        const kept = lines.filter(shown);
        if (kept.length) to.write(kept.map((l) => `${prefix}${l}\n`).join(''));
      };
      from.setEncoding('utf8');
      from.on('data', (chunk) => {
        const lines = (rest + chunk).split('\n');
        rest = lines.pop();
        write(lines);
      });
      from.on('end', () => rest && write([rest]));
    }
    child.on('close', (status) => (forget(), done(status ?? 1)));
  });
}

// The task graph of an `nx` call, without running it.
function graphOf(args) {
  const graph = spawnSync(
    'node',
    ['tools/nx/nx.mjs', ...args.filter((a) => !a.startsWith('--explain')), '--graph=stdout'],
    {
      encoding: 'utf8',
      maxBuffer: 1 << 28,
    },
  );
  if (graph.status !== 0) fail(`the task graph failed:\n${`${graph.stdout}${graph.stderr}`.slice(-2000)}`, 1);
  return parseGraph(graph.stdout);
}

// --- what runs ---

// The commands narrowed to shard N of M (shard.mjs). Every shard must split the same way, so durations come only from the file asked for.
function sharded(commands, text, durations, explain) {
  let shard;
  let seconds;
  try {
    shard = parseShard(text);
    if (durations) seconds = readDurations(durations);
  } catch (error) {
    fail(`shard ${text}, durations ${durations ?? 'none'}: ${error.message}`);
  }
  const parts = [];
  for (const command of commands) {
    const plan = planShard(graphOf(nxArgs(command)), command.targets, shard.index, shard.count, seconds);
    console.log(
      `gate: shard ${shard.index}/${shard.count} (${plan.how}): ${plan.tasks.length} of ${plan.selected} tasks of \`${command.verb} -t ${command.targets.length} targets\``,
    );
    if (explain) for (const task of plan.tasks) console.log(`gate: shard task ${task}`);
    const flags = command.flags.filter((f) => !/^--(base|head|files)=/.test(f));
    if (plan.projects.length)
      parts.push({ verb: 'run-many', targets: command.targets, flags, projects: plan.projects });
  }
  if (!parts.length) console.log(`gate: shard ${shard.index}/${shard.count} has no tasks`);
  return { index: shard.index, commands: explain ? [] : parts };
}

// What levels `all` and `integration` leave to CI: the calls that run the rest, and the targets left out.
function leftToCi(commands, { projects, diff, targets }) {
  const known = { testTargets: TEST.targets, integration: diff[0] !== '--files' };
  // CI has no stock image: the stock tests stay here. Without CI's part, rust-tests-integration runs them.
  const stock = known.integration ? ['rust-tests-stock'] : [];
  const { calls, left } = ciSplit([...targets, ...stock], projects, known);
  const [command] = commands;
  const narrowed = calls.map((call) => ({
    ...command,
    targets: call.targets,
    flags: call.only ? [...command.flags, '--exclude', call.only.map((n) => `!${n}`).join(',')] : command.flags,
  }));
  return { commands: narrowed, left: left.join(', '), integration: known.integration };
}

// The line of a split. Level `integration` asked nobody, so it says what CI will run, not what CI ran.
function leftLine(level, { left, integration }) {
  if (level === 'integration')
    return `left to CI, which runs them on the PR: ${left}; (part): see --exclude. To run them here: mise run test:integration -- --with-ci`;
  const why = integration ? '' : '; a lock or manifest changed, so integration runs here';
  return `left to CI (${CI_CHECKS.join(', ')}): workspace:lint, ${left}${why}; (part): see --exclude`;
}

// The host commands of a level, as `nx` arguments. `ci`: the projects and whether
// anything may be left to CI (levels `all` and `integration`).
async function hostCommands({ level, tier, flags, shard, durations, explain }, ci) {
  const diff = tier.runMany ? [] : diffArgs(process.env.DIGI_GATE_BASE, process.env.DIGI_GATE_HEAD, process.cwd());
  const verb = tier.runMany ? 'run-many' : 'affected';
  const targets = tier.ownedDevice ? tier.targets.filter((t) => levelNameOf('', t) !== 'e2e') : tier.targets;
  // A CI runner has no generated SHARC core and no desktop GUI libraries: the crates tagged `rust-local` are not linted there.
  const noLocal = process.env.CI && targets.includes('rust-clippy') ? ['--exclude', 'tag:rust-local'] : [];
  let commands = [{ verb, diff, targets, flags: [...flags, ...(tier.flags ?? []), ...noLocal] }];
  if (tier.cachedRustTests)
    commands.push({
      verb,
      diff,
      targets: ['rust-tests'],
      flags: ['--exclude', '!tag:rust-cached'],
    });
  commands = commands.filter((c) => c.targets.length);
  const split = ci && !ci.gap ? leftToCi(commands, { projects: ci.projects, diff, targets }) : undefined;
  if (split) commands = split.commands;
  if (explain) for (const c of commands) if (!c.flags.some((f) => f.startsWith('--explain'))) c.flags.push('--explain');
  let index = 1;
  if (shard) {
    if (tier.runMany || tier.ownedDevice) fail('--shard goes with test, changed or integration');
    ({ index, commands } = sharded(commands, shard, durations, explain));
  } else if (level === 'changed' && !explain) {
    const { byFolder } = await import('./local-tests.mjs');
    commands = byFolder(commands, diff);
  }
  const lint = !split && !tier.runMany && tier.targets.includes('lint') && index === 1;
  const ciLine = split ? leftLine(level, split) : ci ? `nothing is left to CI: ${ci.gap}` : undefined;
  return { lint, ciLine, commands: commands.map(nxArgs) };
}

// The device part of a level with `ownedDevice`: what the change selects, the call that builds what those tasks depend on, the
// calls that run exactly them, and the rig preflight. It refuses, before anything runs, a fan-out (without --wide) and a branch
// that is not ready for that many device tests, and at level `all` one whose CI did not pass (device-ready.mjs).
function devicePart(root, { level, wide, allDevices, explain }) {
  const projects = loadProjects(root);
  const base = process.env.DIGI_GATE_BASE;
  const picked = selectTasks(root, projects, { base, gate: true, allDevices });
  const tooWide = wide ? undefined : fanOut(picked.tests);
  if (tooWide) {
    console.error(
      `gate: ${tooWide.count} device test files selected (limit ${tooWide.limit}). Changed files that select the most:\n` +
        tooWide.top.map((t) => `  ${t.file}: ${t.selects} files`).join('\n') +
        '\ngate: narrow the change or its inputs, or pass --wide (mise run test:all -- --wide) to run them all.',
    );
    if (!explain) process.exit(2);
  }
  const deviceRuns = picked.runs.filter((p) => p.target.startsWith('test-device')).length;
  const checks = level === 'all' ? CI_CHECKS : undefined;
  const facts = factsOf(root, process.env);
  const refused = explain ? undefined : deviceGate(deviceRuns, process.env, root, checks, facts);
  if (refused) fail(refused);
  // The dependencies: every task of the graph of the selection that is not itself selected.
  const have = new Map(projects.map((p) => [p.name, new Set(p.targets)]));
  const selected = new Set([...picked.pairs, ...picked.runs].map((p) => `${p.project}:${p.target}`));
  const ids = invocations(picked.pairs, projects).flatMap((call) => Object.keys(graphOf(call).tasks.tasks));
  const deps = [...new Set(ids)]
    .filter((id) => !selected.has(id))
    .map((id) => ({ project: id.slice(0, id.indexOf(':')), target: id.slice(id.indexOf(':') + 1) }))
    .filter((p) => have.get(p.project)?.has(p.target));
  const parallel = `--parallel=${deviceParallel(emulatorBudget(workCores(), process.env.DIGI_BUDGET))}`;
  return {
    facts,
    projects,
    picked,
    prebuild: invocations(deps, projects),
    calls: invocations(picked.runs, projects).map((call) => [...call, parallel]),
    preflight: () => preflight([...selected], configsOf(projects), workspaceFacts(root, projects)),
  };
}

function printSelection({ picked, preflight: check, prebuild, calls }) {
  const why = (list) => [...new Set(list.map((w) => `${w.rule} ${w.file}`))].slice(0, 3).join(', ');
  const lines = [
    `primary device ${picked.primary}: ${picked.allDevices ? 'every device runs' : 'other device runs for changed test files, other-device tests and everyDevice records'}`,
    ...picked.tests.map((t) => `${t.project} ${t.file}: ${t.targets.join(' ')} (${why(t.why)})`),
    ...picked.suites.map((s) => `suite ${s.id} (${why(s.why)})`),
    ...picked.conformance.map((c) => `conformance ${c.id} (${why(c.why)})`),
    picked.basic.length
      ? `${DEVICE_CHECK_BASIC.project}: ${picked.basicRuns.length} device runs (${why(picked.basic)})`
      : `${DEVICE_CHECK_BASIC.project}: not selected (no shared product code changed)`,
  ];
  const rig = check();
  lines.push(`rig preflight: ${rig.deviceRuns.length} device runs, ${rig.problems.length} problems`);
  lines.push(...rig.problems.map((p) => `  ${problemLine(p)}`));
  lines.push(...[...prebuild, ...calls].map((call) => `pnpm nx:pilot ${call.join(' ')}`));
  for (const line of lines) console.log(`gate: ${line}`);
}

// Why CI's selection cannot be the one of this run, or undefined.
function baseGap() {
  if (process.env.CI) return 'this is a CI runner';
  if (process.env.DIGI_GATE_BASE !== 'origin/main' || process.env.DIGI_GATE_HEAD)
    return 'DIGI_GATE_BASE or DIGI_GATE_HEAD is set, and CI compared with main';
  return undefined;
}

// Why level `all` runs everything here, or undefined to leave to CI what CI ran. `--explain` shows the split of a green CI.
const gapOf = ({ explain }, facts) => (explain ? undefined : (baseGap() ?? ciGap(facts, process.env)));

// Why CI may not run what level `integration` would leave to it, or undefined. A lock or manifest change can be missed by the
// selection of the CI job `integration`, and a change of the toolchain image's recipe skips that job (ci.yml).
function unrunGap(root) {
  if (diffArgs(process.env.DIGI_GATE_BASE, undefined, root)[0] === '--files') return 'a lock or manifest changed';
  const listed = spawnSync('tools/ci/toolchain-tag.sh', ['--files'], { cwd: root, encoding: 'utf8' });
  if (listed.status !== 0) return 'tools/ci/toolchain-tag.sh failed, so it is unknown whether CI runs integration';
  const recipe = listed.stdout.split('\n');
  const changed = changedFiles(root, process.env.DIGI_GATE_BASE).files;
  if (changed.some((f) => recipe.includes(f) || f.startsWith('tools/patchkit/toolchain/')))
    return 'the toolchain image changed, and CI skips integration until it is built';
  return undefined;
}

// Level `integration` asks nobody (no PR, no green CI): it leaves to CI what CI will run on the PR.
function ciAhead(root, { withCi }) {
  const gap = (withCi ? '--with-ci' : baseGap()) ?? unrunGap(root);
  return { gap, projects: gap ? [] : loadProjects(root) };
}

// --- the run ---

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const opts = options(process.argv.slice(2));
  const { level, tier, explain } = opts;
  const root = process.cwd();
  process.env.DIGI_GATE_BASE ||= 'origin/main'; // the local main branch is stale in lanes; origin/main is what a PR merges into
  // A CI runner has no shared cache server: the gate neither starts nor asks one (DIGI_NX_REMOTE=0 does the same by hand).
  const noRemote = Boolean(process.env.CI) || process.env.DIGI_NX_REMOTE === '0';
  if (noRemote) process.env.DIGI_NX_REMOTE = '0';
  Object.assign(process.env, tier.env);

  const device = tier.ownedDevice ? devicePart(root, opts) : undefined;
  let ci;
  if (level === 'all') ci = { projects: device.projects, gap: gapOf(opts, device.facts) };
  if (level === 'integration') ci = ciAhead(root, opts);
  const host = await hostCommands(opts, ci);
  const runsDevice = Boolean(device?.calls.length);

  if (device && !runsDevice) console.log('gate: no device test selected');
  if (explain) {
    if (host.lint) console.log(`gate: nx ${WORKSPACE_LINT.join(' ')} (always, whatever is affected)`);
    let status = 0;
    for (const args of host.commands) {
      console.log(`gate: pnpm nx:pilot ${args.join(' ')}`);
      // only `affected` knows `--explain`; `run-many` would run its tasks, so those are listed from the task graph
      if (args[0] === 'affected') status ||= await spawnTagged('pnpm', ['nx:pilot', ...args], process.env);
      else for (const id of Object.keys(graphOf(args).tasks.tasks)) console.log(`gate: task ${id}`);
    }
    if (runsDevice) printSelection(device);
    if (host.ciLine) console.log(`gate: ${host.ciLine}`);
    process.exit(status);
  }

  let narration = console.log;
  const place = new HeavyPlace(`gate ${level}`, {
    cwd: root,
    env: process.env,
    // The line that says how long the wait was is narration; the rest (the place in the queue, an error) is shown.
    say: (line) => {
      const text = runsDevice ? `[host] ${line}` : line;
      if (line.startsWith('benchlock: acquired')) narration(text);
      else console.log(text);
    },
  });
  installShutdown({ place });
  if (host.ciLine) console.log(`gate: ${host.ciLine}`);
  // A run prints its results only (not under CI or DIGI_NX_TICKS): the narration goes to the details file.
  const quiet = !process.env.CI && !process.env.DIGI_NX_TICKS;
  const stamp = () => new Date().toISOString().replace(/[:.]/g, '-');
  const details = quiet ? `out/runs/gate-log/${stamp()}-${process.pid}.txt` : undefined;
  if (details) narration = detailsWriter(resolve(details));
  const divert = (line) => quiet && NARRATION.test(line.replace(/^\[(host|device)\] /, '')) && (narration(line), true);
  const tallies = { host: newTally(), device: newTally() };
  // A pass says what else it rests on: what CI ran, on the commit device-ready.mjs checked (level `all`), or what is left to CI.
  const proof =
    ci &&
    (ci.gap || level === 'integration'
      ? `gate: ${host.ciLine}`
      : `gate: CI ran the rest on ${device.facts.head().slice(0, 10)} (${CI_CHECKS.join(', ')})`);
  // Registered first, so it stands above the outcome.
  process.on('exit', () => place.waitedLine() && console.log(place.waitedLine()));
  if (!details) process.on('exit', (code) => !code && proof && console.log(proof));
  if (details)
    process.on('exit', (code) => {
      for (const line of closingLines(code, Object.values(tallies), details, proof)) console.log(line);
    });
  // The committed objects at the start: a change during the run fails the gate (object-state.mjs).
  const objectsAtStart = objectState('.');
  // The trace of one part (out/runs/gate/<stamp>): Nx's task profile, the emulator slot waits and the reads of the device tests.
  const traceDir = (part) => {
    const dir = resolve('out/runs/gate', stamp() + (runsDevice ? `-${part}` : ''));
    mkdirSync(dir, { recursive: true });
    return dir;
  };

  // One `nx` call of the host or the device part, with the shared cache, its trace and the read audit of what it ran.
  const run = async (args, part, dir = traceDir(part), held = {}) => {
    const tag = runsDevice ? part : '';
    const say = (text) => divert(tag ? `[${tag}] ${text}` : text) || console.log(tag ? `[${tag}] ${text}` : text);
    // Nx prints the quiet `summary` style when it detects an AI agent, so nothing appears until the end;
    // `static-failures-only` prints a line per finished task and the output of the failed ones.
    const styled =
      process.env.NX_DEFAULT_OUTPUT_STYLE || args.some((a) => a.startsWith('--output-style'))
        ? args
        : [...args, '--output-style=static-failures-only'];
    const nx = ['nx:pilot', ...styled];
    const [file, fileArgs] = noRemote
      ? ['pnpm', nx]
      : ['node', ['tools/nx/remote-cache.mjs', 'exec', '--access', 'rw', '--', 'pnpm', ...nx]];
    say(`gate: ${file} ${fileArgs.join(' ')}`);
    say(`gate: trace dir ${dir}`);
    // NX_PROFILE is joined to the cwd by Nx, so it is passed relative.
    const env = { ...process.env, ...held, DIGI_NX_TICKS: '1', DIGI_TRACE_DIR: dir };
    env.NX_PROFILE = relative(root, `${dir}/nx-profile.json`);
    const recording = readAuditRecording(dir, process.env);
    if (recording) Object.assign(env, recording.env);
    const status = await spawnTagged(file, fileArgs, env, tag, {
      onLine: (line) => tallyLine(tallies[part], line),
      hideTicks: quiet,
      divert,
    });
    const mode = readAuditMode(process.env);
    const compare = recording && readAuditComparison(recording, mode);
    if (!compare) return status;
    say(`gate: read audit of the device-test reads (${mode === 'fail' ? 'failing' : 'report only'})`);
    const audit = spawnSync('node', compare, { stdio: 'inherit' }).status;
    if (audit === 0 || mode !== 'fail') return status;
    say('gate: failed because of the read audit: reads the cache key does not cover (docs/TESTING.md "Read audit")');
    return status === 0 ? 1 : status;
  };
  // One after the other, up to the first failure: the later commands would only add output to a failed run.
  // The calls of the host part, the dependency build included, share one heavy-run place.
  const chain = async (commands) => {
    for (const args of commands) {
      let held;
      try {
        held = await place.envFor(args);
      } catch (error) {
        console.error(`gate: ${error.message}`);
        return 1;
      }
      const status = await run(args, 'host', undefined, held);
      if (status) return status;
    }
    return 0;
  };
  const hostChain = async () => {
    const status = await chain([...(host.lint ? [WORKSPACE_LINT] : []), ...host.commands]);
    await place.release();
    return status;
  };

  // The picked tasks, after the rig preflight, with what each was picked for in selection.json (`tia:explain` reads it).
  const deviceChain = async () => {
    const rig = device.preflight();
    for (const p of rig.problems) console.log(`gate:   ${problemLine(p)}`);
    if (rig.problems.length) {
      console.error('gate: rig preflight failed: no device work started');
      return 1;
    }
    const dir = traceDir('device');
    const { tests, basic, conformance, suites, basicRuns, pairs, changed } = device.picked;
    const whys = new Map();
    const add = (id, why) => whys.set(id, [...(whys.get(id) ?? []), ...why]);
    for (const t of tests) for (const target of t.targets) add(`${t.project}:${target}`, t.why);
    for (const { id, why } of [...conformance, ...suites]) add(id, why);
    for (const id of basicRuns) add(id, basic);
    const deviceRuns = [...whys].map(([id, why]) => ({ id, why }));
    writeFileSync(join(dir, 'selection.json'), `${JSON.stringify({ changed, deviceRuns }, null, 2)}\n`);
    console.log(`gate: selected ${pairs.length} device tasks; list in ${relative(root, dir)}/selection.json`);
    // Every call runs and the first failure is the status, so one failure does not hide the others.
    let status = 0;
    for (const args of device.calls) {
      const got = await run(args, 'device', dir);
      status ||= got;
    }
    return status;
  };

  // First what the device tasks depend on, then both parts at the same time; a failure in one does not stop the other.
  const built = runsDevice ? await chain(device.prebuild) : 0;
  if (built) console.error('gate: building the device dependencies failed; the device part did not start');
  const [quick, picked] = await Promise.all([hostChain(), runsDevice && !built ? deviceChain() : 0]);
  // The coverage map of the device runs of a recording gate (`mise run tia:record`): a step after the run, never a failure of it.
  if (level === 'all' && process.env.DIGI_GATE_COVERAGE === '1') {
    const map = spawnSync('node', ['tools/devtools/coverage_map.ts'], { stdio: 'inherit' });
    if (map.status !== 0) console.log(`gate: coverage map exited ${map.status} (not a gate failure)`);
  }
  const moved = changedObjects(objectsAtStart, objectState('.'));
  if (moved.length) console.error(objectChangeMessage(moved));
  const code = moved.length ? 1 : ([built, quick, picked].find(Boolean) ?? 0);
  process.exit(code);
}
