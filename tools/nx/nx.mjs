// The one launcher for Nx (`pnpm nx:pilot`): one CPU budget, one priority. The build lock is taken per task (tools/nx/bench-lock.mjs), not here.
// Nx has no per-kind limits, so the per-target counts (Vitest workers, emulators, cargo jobs)
// come from this budget and reach the targets through environment variables.
import { spawn, spawnSync } from 'node:child_process';
import { createWriteStream, lstatSync, mkdirSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import {
  LAUNCHER_NICE,
  MODE_CORES,
  NARROW_RUN,
  benchHolders,
  budget,
  emulatorBudget,
  heavyJobShare,
  idleCores,
  jobShare,
  nextestThreads,
  niceCommand,
  nxTaskShare,
  reserve,
  workCores,
} from './resources.mjs';
import { benchlockCommand, isHeavyRun } from './bench-lock.mjs';
import { DEVICE_RUN_LIMIT, deviceGate, namedDeviceRuns } from './device-ready.mjs';
import { hasUnboundedHeavyTask, parseGraph } from './heavy-tasks.mjs';
import { NxCompactor } from './failures.mjs';
import { hintFor } from './rerun.mjs';
import { LAUNCHER_ENV, LauncherRuns } from './launcher-runs.mjs';

export function runsTasks(args) {
  const first = args[0];
  const runs =
    first === 'run' || first === 'run-many' || first === 'affected' || (first?.includes(':') && !first.startsWith('-'));
  if (!runs) return false;
  return !args.some((arg) => ['--graph', '--explain', '--help'].some((flag) => arg === flag || arg.startsWith(flag)));
}

// Tasks a run starts, from the invocation alone: `run P:T` is one; run-many with explicit projects (no pattern, tag or
// exclusion) and targets is projects x targets; anything else (affected, all projects, tags) is unknown (Infinity).
export function runSize(args) {
  const first = args[0];
  const spec = first === 'run' ? args[1] : first;
  if ((first === 'run' || first?.includes(':')) && spec?.includes(':') && !spec.startsWith('-')) return 1;
  if (first !== 'run-many') return Infinity;
  const flag = (names) => {
    for (let i = 0; i < args.length; i++) {
      for (const name of names) {
        if (args[i] === name) return args[i + 1];
        if (args[i].startsWith(`${name}=`)) return args[i].slice(name.length + 1);
      }
    }
    return undefined;
  };
  const projects = flag(['-p', '--projects'])?.split(',').filter(Boolean);
  const targets = targetsOf(args);
  if (!projects?.length || !targets.length) return Infinity;
  if (projects.some((p) => /[*!~]|^tag:/.test(p)) || flag(['--exclude'])) return Infinity;
  return projects.length * targets.length;
}

// The tags every project of a run shares that matter for its level: `rust-cached` when the run selects tagged crates only (a tag
// filter naming it, or explicit projects all of them), so their rust-tests count as unit level. The tag of the project graph is the
// one source; only rust-tests have a level that depends on it, so only such a run asks (`query` runs Nx and gives its stdout).
export function runTags(args, query) {
  if (args.some((arg) => arg.includes('rust-cached'))) return ['rust-cached'];
  const projects = listedProjects(args);
  if (!projects.length || projects.some((p) => /[*!~]|^tag:/.test(p))) return [];
  if (!targetsOf(args).includes('rust-tests')) return [];
  try {
    const tagged = JSON.parse(query(['show', 'projects', '-p', 'tag:rust-cached', '--json']));
    return projects.every((p) => tagged.includes(p)) ? ['rust-cached'] : [];
  } catch {
    return [];
  }
}

// The projects an invocation lists (`-p a,b`, `--projects=a`, or the project of `run a:target`), patterns included.
function listedProjects(args) {
  const named =
    args.find((arg, i) => ['-p', '--projects'].includes(args[i - 1])) ??
    args.find((arg) => arg.startsWith('--projects='))?.slice(11);
  const spec = args[0] === 'run' ? args[1] : args[0];
  const list = named
    ? named.split(',')
    : spec?.includes(':') && !spec.startsWith('-')
      ? [spec.slice(0, spec.lastIndexOf(':'))]
      : [];
  return list.filter(Boolean);
}

// The device runs an invocation names (Infinity when it can't tell), a `test-device` target outside `-t` included.
function deviceRunsOf(args) {
  const targets = targetsOf(args);
  const stray = args.flatMap((a) => a.split(',')).some((a) => a.startsWith('test-device') && !targets.includes(a));
  return stray ? Infinity : namedDeviceRuns(targets, listedProjects(args));
}

// The explicit projects of a run, or [''] when unnamed.
function projectsOf(args) {
  const list = listedProjects(args);
  const exact = list.filter((p) => p && !/[*!~]|^tag:/.test(p));
  return exact.length ? exact : [''];
}

function targetsOf(args) {
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    for (const flag of ['-t', '--targets', '--target']) {
      if (arg === flag) return args[i + 1]?.split(',').filter(Boolean) ?? [];
      if (arg.startsWith(`${flag}=`))
        return arg
          .slice(flag.length + 1)
          .split(',')
          .filter(Boolean);
    }
  }
  const spec = args[0] === 'run' ? args[1] : args[0];
  if (spec?.includes(':') && !spec.startsWith('-')) return [spec.slice(spec.lastIndexOf(':') + 1)];
  return [];
}

// The arguments of the graph query: `--graph=stdout` goes before the first `--`, as what follows it is forwarded to the tasks.
export function graphArgs(args) {
  const split = args.indexOf('--');
  const at = split < 0 ? args.length : split;
  return [...args.slice(0, at), '--graph=stdout', ...args.slice(at)];
}

// Whether a run (whose targets are heavy by name) takes the heavy slot: the task graph of the run's own arguments holds a heavy task
// that no emulator slot bounds (tools/nx/heavy-tasks.mjs). A run with no task takes none. A failed call or unreadable output
// takes the slot, with one line on `warn`.
export function needsHeavySlot(args, run, warn = () => {}) {
  try {
    return hasUnboundedHeavyTask(parseGraph(run(graphArgs(args))));
  } catch (error) {
    warn(`nx: heavy-run graph unavailable, taking the slot: ${String(error.message).trim().split('\n')[0]}`);
    return true;
  }
}

export const nxCommand = (query) => niceCommand(LAUNCHER_NICE, ['pnpm', 'exec', 'nx', ...query]);

export const queryNx = (env) => (query) => {
  const [file, ...argv] = nxCommand(query);
  const done = spawnSync(file, argv, { env, encoding: 'utf8', maxBuffer: 1 << 30 });
  if (done.status !== 0) throw new Error(done.stderr);
  return done.stdout;
};

// Whether an invocation is heavy by its names. It takes a heavy-run place when `needsHeavySlot` agrees too.
export const heavyByName = (args, query) =>
  runsTasks(args) && isHeavyRun(targetsOf(args), runTags(args, query), projectsOf(args));

// The environment of every Nx call of this checkout.
export const nxEnv = (env, cwd) => ({
  ...gateEnv(env),
  NX_CACHE_DIRECTORY: `${cwd}/.nx/cache`,
  NX_WORKSPACE_DATA_DIRECTORY: `${cwd}/.nx/workspace-data`,
  NX_DAEMON: 'false',
  NX_NO_CLOUD: 'true',
});

// Plain launcher runs read and write the shared remote cache when its server already answers; they
// never start it. `remote-cache.mjs exec` (the gate) sets the Nx variables first and wins.
export function usesRemote(args, env) {
  return (
    runsTasks(args) &&
    env.DIGI_NX_REMOTE !== '0' &&
    !env.NX_SELF_HOSTED_REMOTE_CACHE_SERVER &&
    !args.some((arg) => arg === '--skip-nx-cache' || arg.startsWith('--skip-nx-cache='))
  );
}

// Task runs print compact output: no line for a passed task, a line and the first failure block for each
// failed one (tools/nx/failures.mjs); the full output goes to out/runs/nx/<stamp>.log. `--verbose` or DIGI_NX_VERBOSE=1
// keeps Nx's own output, as does any other `--output-style` or NX_DEFAULT_OUTPUT_STYLE.
export function compactArgs(args, env) {
  const verbose = args.includes('--verbose') || (env.DIGI_NX_VERBOSE && env.DIGI_NX_VERBOSE !== '0');
  const style = args.find((arg) => arg.startsWith('--output-style'));
  if (!runsTasks(args) || verbose || env.NX_DEFAULT_OUTPUT_STYLE) return undefined;
  if (style && style !== '--output-style=static-failures-only') return undefined;
  if (style) return args;
  const split = args.indexOf('--');
  const at = split < 0 ? args.length : split;
  return [...args.slice(0, at), '--output-style=static-failures-only', ...args.slice(at)];
}

// `dk:dev --test` is the one way to run against a kept daemon: it sets DIGI_KEPT_TEST for its own vitest child. A run through this launcher (the gate,
// a device-test target) never inherits it from a shell, so a gate always starts a fresh daemon.
export function gateEnv(env) {
  const { DIGI_KEPT_TEST: _kept, ...rest } = env;
  return rest;
}

// In a lane (a worktree: `.git` is a file) `out` must be the symlink to the main tree's out/. A real directory there (a restore or a clean replaced it) hides the toolchains.
export function outLinkProblem(root) {
  const stat = (p) => {
    try {
      return lstatSync(p);
    } catch {
      return undefined;
    }
  };
  if (!stat(`${root}/.git`)?.isFile()) return undefined;
  const out = stat(`${root}/out`);
  if (!out || out.isSymbolicLink()) return undefined;
  return `${root}/out is a real directory, not the symlink to the main tree's out/ (toolchains and caches are missing). Move it aside (mv out out.orphan-$(date +%s)) and run tools/devtools/worktree-setup.sh to link it again.`;
}

async function main() {
  const args = process.argv.slice(2);
  const cwd = process.cwd();
  const outProblem = outLinkProblem(cwd);
  if (outProblem) {
    console.error(`nx: ${outProblem}`);
    process.exit(2);
  }
  let b;
  let emulators;
  try {
    b = budget(workCores(), process.env.DIGI_BUDGET);
    emulators = emulatorBudget(workCores(), process.env.DIGI_BUDGET);
  } catch (error) {
    console.error(`nx: ${error.message}`);
    process.exit(2);
  }
  const env = nxEnv(process.env, cwd);
  // The run's directory: the launcher log's stem. Per-test records (tests.jsonl) of the run's tasks go there; it is not a cache input.
  const runStem = `${new Date().toISOString().replace(/[:.]/g, '-')}-${process.pid}`;
  env.DIGI_RUN_DIR ??= `${cwd}/out/runs/nx/${runStem}`;
  // Machine-wide folders of the benchlock and of the outermost launcher runs, both in out/ (one folder for every lane).
  const lockPath = process.env.BENCHLOCK_PATH || `${cwd}/out/.benchlock`;
  // The Nx tasks are shared by the outermost runs alive now, this one included (resources.mjs nxTaskShare); a run under another
  // (a gate's nx, a task that calls the launcher) inherits its parent's value through NX_PARALLEL and is not counted. The count is
  // taken now, so a run that then queues for a heavy-run slot counts while it waits and does not see runs that start later.
  const runs = new LauncherRuns(`${lockPath}.runs`);
  let nxTasks = String(b.nxTasks);
  if (runsTasks(args) && !runs.nested(process.env)) {
    const joined = runs.join(process.pid);
    process.on('exit', joined.release);
    env[LAUNCHER_ENV] = String(process.pid);
    nxTasks = String(nxTaskShare(b.nxTasks, joined.runs));
  }
  env.NX_PARALLEL ??= process.env.DIGI_NX_PARALLEL || nxTasks;
  env.REGRESSION_JOBS ??= String(b.workers);
  env.DIGI_JOBS ??= String(b.jobs);
  // Checked before anything starts. `nx test-device P` (the target as the verb) runs tasks too.
  if (runsTasks(args[0]?.startsWith('test-device') ? ['run', ...args] : args)) {
    const count = deviceRunsOf(args);
    const refused = count >= DEVICE_RUN_LIMIT && deviceGate(count, env, cwd);
    if (refused) {
      console.error(`nx: ${refused}`);
      process.exit(2);
    }
  }
  // A whole device or integration run holds one machine-wide heavy-run slot while it runs, so at most DIGI_HEAVY_SLOTS start at once
  // and the rest queue (tools/devtools/heavy_admission.py); the builds it starts take build slots as before. The command prefix
  // that takes the slot, or undefined when the run takes none (also with BENCHLOCK=0).
  // A nested launcher (DIGI_HEAVY_HOLDER set) runs under a slot already held: no graph call.
  const heavy = heavyByName(args, queryNx(env));
  const heavyPrefix =
    heavy && !process.env.DIGI_HEAVY_HOLDER && needsHeavySlot(args, queryNx(env), console.error)
      ? benchlockCommand('heavy', `nx ${args.join(' ')}`.slice(0, 100), [], process.env)
      : undefined;
  // One run's share of the cores: a run heavy by its target names divides by the heavy-run slots (resources.mjs heavyJobShare),
  // whether or not it takes the slot; any other run by the holders of the shared benchlock now (jobShare).
  const share = heavy
    ? heavyJobShare(b.budget)
    : jobShare(b.budget, benchHolders(`${lockPath}.d`), process.env.DIGI_BENCH_SLOT === 'held');
  env.CARGO_BUILD_JOBS ??= String(share);
  try {
    if (env.NEXTEST_TEST_THREADS === undefined) {
      // A narrow run decides to take the machine only when its idle cores say so (nextestThreads); a wide run needs no sample.
      const size = runSize(args);
      const sampled =
        size <= NARROW_RUN &&
        !process.env.DIGI_NEXTEST_THREADS &&
        runsTasks(args) &&
        targetsOf(args).some((target) => target.startsWith('rust-tests'));
      const idle = sampled ? await idleCores() : undefined;
      env.NEXTEST_TEST_THREADS = String(
        nextestThreads(share, size, process.env.DIGI_NEXTEST_THREADS, { idle, keep: sampled ? reserve() : 0 }),
      );
    }
  } catch (error) {
    console.error(`nx: ${error.message}`);
    process.exit(2);
  }

  let command = ['pnpm', 'exec', 'nx', ...args];
  if (runsTasks(args)) {
    command = niceCommand(LAUNCHER_NICE, command);
    const remote = usesRemote(args, env);
    if (remote)
      command = [
        'node',
        fileURLToPath(new URL('remote-cache.mjs', import.meta.url)),
        'exec',
        '--access',
        'rw',
        '--no-start',
        '--',
        ...command,
      ];
    if (heavyPrefix) command = [...heavyPrefix, ...command];
    console.error(
      `nx: budget ${b.budget}: ${env.NX_PARALLEL} Nx tasks, ${b.workers} vitest workers, ${emulators.tasks} emulators on ${emulators.budget} cores (at most ${Math.floor(emulators.budget / MODE_CORES.sharc)} coupled), ${b.jobs} script jobs, ${env.CARGO_BUILD_JOBS} cargo jobs, ${env.NEXTEST_TEST_THREADS} nextest threads${remote ? ', remote' : ''}`,
    );
  }
  const compact = compactArgs(args, process.env);
  if (!compact) {
    const child = spawn(command[0], command.slice(1), { stdio: 'inherit', env });
    child.on('error', (error) => {
      throw error;
    });
    child.on('close', (status) => process.exit(status ?? 1));
    return;
  }
  // The same command with the quiet style; the output is read through the filter and kept whole in the log.
  const at = command.length - args.length;
  const full = [...command.slice(0, at), ...compact];
  const dir = `${cwd}/out/runs/nx`;
  mkdirSync(dir, { recursive: true });
  const logPath = `${dir}/${runStem}.log`;
  const log = createWriteStream(logPath);
  const started = Date.now();
  const filter = new NxCompactor({
    print: (line) => console.log(line),
    logPath,
    hint: hintFor,
    ticks: [env.CI, env.DIGI_NX_TICKS].some(Boolean),
    ci: Boolean(env.CI),
    elapsed: () => (Date.now() - started) / 1000,
  });
  const child = spawn(full[0], full.slice(1), { stdio: ['inherit', 'pipe', 'pipe'], env });
  for (const stream of [child.stdout, child.stderr]) {
    stream.setEncoding('utf8');
    stream.on('data', (chunk) => {
      log.write(chunk);
      filter.push(chunk);
    });
  }
  child.on('error', (error) => {
    throw error;
  });
  child.on('close', (status) => {
    filter.end(status ?? 1);
    log.end(() => process.exit(status ?? 1));
  });
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
