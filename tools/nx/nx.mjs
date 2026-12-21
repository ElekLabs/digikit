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
  reserve,
  workCores,
} from './resources.mjs';
import { benchlockCommand, isHeavyRun } from './bench-lock.mjs';
import { NxCompactor } from './failures.mjs';
import { hintFor } from './rerun.mjs';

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

// The tags every project of a run shares that matter for its level: `rust-cached` when the run selects hermetic crates only
// (a tag filter naming it, or explicit projects all of them), so their rust-tests count as unit level.
async function runTags(args) {
  if (args.some((arg) => arg.includes('rust-cached'))) return ['rust-cached'];
  const spec = args[0] === 'run' ? args[1] : args[0];
  const named =
    args.find((arg, i) => ['-p', '--projects'].includes(args[i - 1])) ??
    args.find((arg) => arg.startsWith('--projects='))?.slice(11);
  const projects = named
    ? named.split(',')
    : spec?.includes(':') && !spec.startsWith('-')
      ? [spec.slice(0, spec.lastIndexOf(':'))]
      : [];
  if (!projects.length || projects.some((p) => /[*!~]|^tag:/.test(p))) return [];
  const { HERMETIC, LIB_TESTS } = await import('./cargo.mjs');
  return projects.every((p) => p in HERMETIC || p in LIB_TESTS) ? ['rust-cached'] : [];
}

// The explicit projects of a run (`-p a,b`, `--projects=a`, or the project of `run a:target`), or [''] when unnamed.
function projectsOf(args) {
  const named =
    args.find((arg, i) => ['-p', '--projects'].includes(args[i - 1])) ??
    args.find((arg) => arg.startsWith('--projects='))?.slice(11);
  const spec = args[0] === 'run' ? args[1] : args[0];
  const list = named
    ? named.split(',')
    : spec?.includes(':') && !spec.startsWith('-')
      ? [spec.slice(0, spec.lastIndexOf(':'))]
      : [];
  const exact = list.filter((p) => p && !/[*!~]|^tag:/.test(p));
  return exact.length ? exact : [''];
}

function targetsOf(args) {
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    for (const flag of ['-t', '--targets']) {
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

// The `nx show projects` query that lists the projects an `nx affected` run would run tasks for, or undefined. It answers only for an
// argument list made entirely of the forms below, with at least one target; any other argument (an unknown flag, a stray value, `--`,
// a flag without its value) is doubt, and the caller then takes the slot.
//   one value, `--flag V` or `--flag=V`:  --base --head --exclude -p --projects -t --targets --target
//   values up to the next flag:           --files A B ...
//   switches:                             --uncommitted --untracked   (they change the selection: forwarded)
//   no effect on the selection:           --skip-nx-cache, --output-style V or --output-style=V   (dropped)
const SELECT = {
  '--base': '--base',
  '--head': '--head',
  '--exclude': '--exclude',
  '-p': '--projects',
  '--projects': '--projects',
};
const TARGET = ['-t', '--targets', '--target'];
export function affectedQuery(args) {
  if (args[0] !== 'affected') return undefined;
  const kept = [];
  const targets = [];
  for (let i = 1; i < args.length; i++) {
    const [name, ...inline] = args[i].split('=');
    const value = inline.length ? inline.join('=') : undefined;
    const take = () => value ?? (args[i + 1] !== undefined && !args[i + 1].startsWith('-') ? args[++i] : undefined);
    if (['--uncommitted', '--untracked'].includes(args[i])) kept.push(args[i]);
    else if (args[i] === '--skip-nx-cache') continue;
    else if (name === '--output-style') {
      if (take() === undefined) return undefined;
    } else if (name === '--files') {
      const files = value !== undefined ? [value] : [];
      while (value === undefined && args[i + 1] !== undefined && !args[i + 1].startsWith('-')) files.push(args[++i]);
      if (!files.length) return undefined;
      kept.push('--files', ...files);
    } else if (Object.hasOwn(SELECT, name) || TARGET.includes(name)) {
      // `--exclude` and `-p` values may start with `!` or `tag:`, never with `-`
      const v = take();
      if (!v) return undefined;
      if (TARGET.includes(name)) targets.push(...v.split(',').filter(Boolean));
      else kept.push(`${SELECT[name]}=${v}`);
    } else return undefined;
  }
  if (!targets.length) return undefined;
  return ['show', 'projects', '--affected', '--json', `--withTarget=${targets.join(',')}`, ...kept];
}

// Whether an `affected` run has no task, so that it need not wait for the heavy slot. Any doubt or a failed query counts as "has tasks".
export function nothingAffected(args, run) {
  const query = affectedQuery(args);
  if (!query) return false;
  try {
    const out = run(query);
    return JSON.parse(out.split('\n').findLast((line) => line.startsWith('['))).length === 0;
  } catch {
    return false;
  }
}

const queryNx = (env) => (query) => {
  const done = spawnSync('pnpm', ['exec', 'nx', ...query], { env, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(done.stderr);
  return done.stdout;
};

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

// Task runs print compact output: one line per task and the first failure block of each failed task
// (tools/nx/failures.mjs); the full output goes to out/runs/nx/<stamp>.log. `--verbose` or DIGI_NX_VERBOSE=1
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
// test-subset, a device-test target) never inherits it from a shell, so a gate always starts a fresh daemon.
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
  const env = {
    ...gateEnv(process.env),
    NX_CACHE_DIRECTORY: `${cwd}/.nx/cache`,
    NX_WORKSPACE_DATA_DIRECTORY: `${cwd}/.nx/workspace-data`,
    NX_DAEMON: 'false',
    NX_NO_CLOUD: 'true',
  };
  // The run's directory: the launcher log's stem. Per-test records (tests.jsonl) of the run's tasks go there; it is not a cache input.
  const runStem = `${new Date().toISOString().replace(/[:.]/g, '-')}-${process.pid}`;
  env.DIGI_RUN_DIR ??= `${cwd}/out/runs/nx/${runStem}`;
  env.NX_PARALLEL ??= process.env.DIGI_NX_PARALLEL || String(b.nxTasks);
  env.REGRESSION_JOBS ??= String(b.workers);
  env.DIGI_JOBS ??= String(b.jobs);
  // A whole device or integration run holds one machine-wide heavy-run slot while it runs, so at most DIGI_HEAVY_SLOTS start at once
  // and the rest queue (tools/devtools/heavy_admission.py); the builds it starts take build slots as before. The command prefix
  // that takes the slot, or undefined when the run takes none (also with BENCHLOCK=0).
  const heavyPrefix =
    runsTasks(args) &&
    isHeavyRun(targetsOf(args), await runTags(args), projectsOf(args)) &&
    !nothingAffected(args, queryNx(env))
      ? benchlockCommand('heavy', `nx ${args.join(' ')}`.slice(0, 100), [], process.env)
      : undefined;
  // One run's share of the cores: a heavy run divides by the heavy-run slots (resources.mjs heavyJobShare); any other run by the
  // holders of the shared benchlock now (jobShare).
  const lockPath = process.env.BENCHLOCK_PATH || `${cwd}/out/.benchlock`;
  const share = heavyPrefix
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
