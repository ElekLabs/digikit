// Machine resources for the Nx launcher (tools/nx/nx.mjs) and the emulator slots (tools/devtools/emu-slot.mjs).
// This file is the one home of the policy: how many emulators may run at most, and how many cores stay free.
import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { availableParallelism, cpus, getPriority, totalmem } from 'node:os';

// Cores of one emulator by DSP mode (the records' `dsp`, device-tests.mjs `taskMode`): the p90 of the measured CPU of one running
// emulator, rounded up to a whole core. Source: 2918 samples of the status dashboard (out/status/samples.jsonl, 2026-12-01
// 09:48-11:19 UTC, 16-core machine under load from several sessions), single-emulator slots, first 30 s of each ignored:
// zero 537 samples, mean 84%, p90 100% -> 1 core; sharc 557 samples, mean 115%, p90 142% -> 2 cores. (The earlier guess was 3 for sharc.)
export const MODE_CORES = { zero: 1, sharc: 2 };
// Cores per emulator for the ceiling of emulators: the cheapest mode. The core budget (budget().budget, summed over the
// running tasks by emu-slot.mjs) is what keeps coupled runs from filling every slot.
export const EMULATOR_CORES = MODE_CORES.zero;
// A narrow Rust test run (nextestThreads) takes the machine only when its idle cores say so; the idle cores come from two CPU
// samples this far apart. Emulator admission (emu-slot.mjs) does not look at idle cores: the core budget alone decides.
export const SAMPLE_MS = 1000;

// Priorities are absolute: the launcher runs at niceness LAUNCHER_NICE and a cargo build (rust-env.mjs) at BUILD_NICE, whatever
// niceness the caller has. `niceCommand` adds only what is missing from the current niceness, so a launcher inside a launcher
// stays at 10, a build inside the launcher ends at 20, and emulators keep the CPU. A process already at or past the target keeps
// its command unchanged. `nice` does not exist on win32: the command is unchanged.
export const LAUNCHER_NICE = 10;
export const BUILD_NICE = 20;
export const niceCommand = (target, command, platform = process.platform, current = getPriority) => {
  if (platform === 'win32') return command;
  const missing = target - current();
  return missing > 0 ? ['nice', '-n', String(missing), ...command] : command;
};

export const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));

const sysctl = (name) => {
  const { stdout } = spawnSync('sysctl', ['-n', name], { encoding: 'utf8' });
  const n = Number(stdout);
  return n > 0 ? n : 0;
};

// Logical cores in total, and the split on Apple Silicon. Elsewhere all cores count as performance cores.
export function coreCounts() {
  const total = availableParallelism();
  if (process.platform === 'darwin') {
    const performance = sysctl('hw.perflevel0.logicalcpu');
    if (performance > 0) return { total, performance, efficiency: sysctl('hw.perflevel1.logicalcpu') };
  }
  return { total, performance: total, efficiency: 0 };
}

// Cores for our work: the performance cores on Apple Silicon, so the efficiency cores stay free for the
// rest of the machine. Otherwise all cores but two.
export function workCores() {
  const { total, performance, efficiency } = coreCounts();
  return efficiency > 0 ? performance : total - 2;
}

// Most emulators at once: EMULATOR_CORES each, and two GB of RAM each.
export function ceiling(work = workCores(), ramBytes = totalmem()) {
  return Math.max(1, Math.min(Math.floor(work / EMULATOR_CORES), Math.floor(ramBytes / 2 ** 30 / 2)));
}

// Cores that stay free for the rest of the machine: the efficiency cores on Apple Silicon, else a quarter of the cores.
// Read only by nx.mjs, for nextestThreads; emulator admission does not use it.
export function reserve(env = process.env) {
  const set = env.DIGI_EMU_RESERVE;
  if (set !== undefined && set !== '') {
    const n = Number(set);
    if (!Number.isInteger(n) || n < 0) throw new Error(`DIGI_EMU_RESERVE must be a non-negative integer, got ${set}`);
    return n;
  }
  const { total, efficiency } = coreCounts();
  return efficiency > 0 ? efficiency : Math.max(2, Math.floor(total / 4));
}

const cpuTimes = () =>
  cpus().map(({ times }) => ({ idle: times.idle, total: Object.values(times).reduce((a, b) => a + b, 0) }));

// Idle core-equivalents over all cores, from two samples of the CPU times `ms` apart.
export async function idleCores(ms = SAMPLE_MS) {
  const before = cpuTimes();
  await new Promise((resolve) => setTimeout(resolve, ms));
  const after = cpuTimes();
  let idle = 0;
  after.forEach((now, i) => {
    const total = now.total - before[i].total;
    if (total > 0) idle += (now.idle - before[i].idle) / total;
  });
  return idle;
}

// Device runs (Nx tasks of one emulator each) the gate's device selection starts at once, as one `nx run-many --parallel`
// (test-subset.mjs). emu-slot.mjs still admits each emulator by slots and the core budget, so this is the ceiling, not a promise.
// Start of the serial-gate fix (docs/TESTING.md "Gate device parallelism"): raise it once a proving gate shows no extra failures.
export const DEVICE_RUNS_AT_ONCE = 4;
export const deviceParallel = (b) => Math.max(1, Math.min(DEVICE_RUNS_AT_ONCE, b.tasks));

export function budget(work, override) {
  let b;
  if (override !== undefined && override !== '') {
    b = Number(override);
    if (!Number.isInteger(b) || b < 1) throw new Error(`DIGI_BUDGET must be a positive integer, got ${override}`);
  } else {
    b = Math.max(2, work);
  }
  // Nx tasks follow the emulator ceiling.
  const tasks = ceiling(b);
  const workers = 1;
  // Nextest threads per Rust test task: ceil(B / tasks) was 2 when tasks were B/2; tasks now follow the emulator ceiling (about B).
  const threads = 2;
  const jobs = clamp(Math.floor(b / 2), 1, 6);
  // Nx task slots are not emulators: device tasks wait for an emulator slot while holding one, so Nx runs
  // twice as many tasks as `tasks` (the emulator slot count, not the core limit) and the other task kinds (Rust, lint, gate targets) are not starved.
  const nxTasks = 2 * tasks;
  return { budget: b, tasks, nxTasks, workers, threads, jobs };
}

// Nx tasks of one launcher run when `runs` outermost launcher runs are alive on the machine (this one included): the budget's
// nxTasks divided by them, at least NX_TASK_FLOOR. Every run used to start the whole budget (24) whatever else ran; ten gates
// at once put 240 tasks on 12 cores. The floor is two per device run the gate starts at once: device tasks hold an Nx task
// slot while they wait for an emulator slot, so with fewer than DEVICE_RUNS_AT_ONCE waiting ones would fill every slot and
// block the lint, unit and build tasks behind them; the other half of the floor is for those. Never above the total.
export const NX_TASK_FLOOR = 2 * DEVICE_RUNS_AT_ONCE;
export const nxTaskShare = (total, runs, floor = NX_TASK_FLOOR) =>
  Math.min(total, Math.max(floor, Math.floor(total / Math.max(1, runs))));

// Cores that all emulators together may use at most. With 12 performance cores and three heavy runs the machine had no idle time
// and unit tests hit their 5 s limit in about 5% of runs (1-2% before), so emulators keep to 8 and the rest of the work (cargo jobs,
// Nx tasks, script jobs) keeps the full budget.
export const EMULATOR_CORES_LIMIT = 8;

// The one place for "the cores emulators may use together" and the slots they fill: the smaller of the machine budget and
// EMULATOR_CORES_LIMIT. An explicitly set DIGI_BUDGET wins unchanged, for experiments. Returns { budget, tasks }.
export function emulatorBudget(work, override) {
  const b = budget(work, override);
  if (override !== undefined && override !== '') return { budget: b.budget, tasks: b.tasks };
  const cores = Math.min(b.budget, EMULATOR_CORES_LIMIT);
  return { budget: cores, tasks: ceiling(cores) };
}

// Nextest threads of one Rust test task, by the size of the run. A run of at most NARROW_RUN tasks has the machine
// to itself and splits the budget between them; a wide run keeps WIDE_THREADS (many tasks share the budget).
// `tasks` is the launcher's estimate from the invocation (nx.mjs runSize), Infinity when it cannot tell.
// `idle` (idle cores at decision time) and `keep` (the reserve) cap the narrow count: two sessions' narrow runs would otherwise each
// take the whole budget (the benchlock is shared, so they overlap); the count never goes below WIDE_THREADS.
// DIGI_NEXTEST_THREADS (positive integer) overrides.
export const WIDE_THREADS = 2;
export const NARROW_RUN = 3;
export function nextestThreads(b, tasks, override, { idle, keep = 0 } = {}) {
  if (override !== undefined && override !== '') {
    const n = Number(override);
    if (!Number.isInteger(n) || n < 1)
      throw new Error(`DIGI_NEXTEST_THREADS must be a positive integer, got ${override}`);
    return n;
  }
  if (!Number.isFinite(tasks) || tasks > NARROW_RUN) return WIDE_THREADS;
  const share = Math.floor(b / Math.max(1, tasks));
  const free = idle === undefined ? Infinity : Math.floor(idle - keep);
  return Math.max(WIDE_THREADS, Math.min(share, free));
}

// Dry computation: how many tasks start at once on `cores` cores with `slots` slots, from `sharc` coupled and `zero`
// zero-DSP tasks. Coupled tasks are served first (emu-slot.mjs priority), so they take their cores before the zero ones.
export function startAtOnce({ sharc = 0, zero = 0 }, cores, slots) {
  const coupled = Math.min(sharc, Math.floor(cores / MODE_CORES.sharc), slots);
  const lean = Math.min(zero, cores - coupled * MODE_CORES.sharc, slots - coupled);
  return { sharc: coupled, zero: lean };
}

// Whether a process lives (EPERM: it lives, owned by another user). The one liveness test of the sidecar counts.
export function pidAlive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === 'EPERM';
  }
}

// Heavy runs of other sessions hold benchlock slots (tools/devtools/benchlock.py: sidecars `<lock>.d/<pid>.<n>.json`). Counts the
// holders whose process lives; `alive` is a test seam. Read once at a launcher's start, never reserved: a count that is a
// moment old only makes the share a little large or small.
export function benchHolders(dir, alive = pidAlive) {
  let names;
  try {
    names = readdirSync(dir).filter((name) => name.endsWith('.json'));
  } catch {
    return 0;
  }
  return names.filter((name) => {
    try {
      const holder = JSON.parse(readFileSync(`${dir}/${name}`, 'utf8'));
      return holder.mode !== 'heavy' && alive(holder.pid); // a heavy-run holder is the run itself, not a build slot
    } catch {
      return false;
    }
  }).length;
}

// Cargo jobs and nextest threads (the per-run core cap) of one heavy run: the work cores divided among the holders and this run,
// at least JOB_FLOOR. With no other holder the run takes the whole budget; four holders at B=12 get 3 each (the 48 rustc jobs
// that starved the merge gate were four runs of 12). A run already inside a holder (`nested`) is one of the holders counted.
// This is the one owner of the share: nx.mjs exports it, and a value already in the environment wins there.
export const JOB_FLOOR = 2;
export function jobShare(work, holders, nested = false) {
  const runs = Math.max(1, holders + (nested ? 0 : 1));
  return clamp(Math.floor(work / runs), Math.min(JOB_FLOOR, work), work);
}

// Compile jobs of one cargo build: the cores divided by the benchlock slots, because a build holds one slot and up to that many
// builds run at once (tools/devtools/benchlock.py `slots()` reads the same DIGI_BENCH_SLOTS, default 4). Without a cap each build
// started one rustc per core and a cold lane thrashed. The owner of the cap: rust-env.mjs sets it, and the daemon and coupled targets ask `cargo-jobs.mjs`.
export const DEFAULT_BENCH_SLOTS = 4;
export const benchSlots = (env = process.env) => {
  const n = Number.parseInt(env.DIGI_BENCH_SLOTS ?? '', 10);
  return Number.isFinite(n) ? Math.max(1, n) : DEFAULT_BENCH_SLOTS;
};
// Build jobs of a heavy run (a device or integration run that takes a heavy-run slot): the cores divided by the heavy-run slots, not
// by the holders now. Up to that many heavy runs are active at once, and a run computes its share before it queues, so a count of
// current holders is out of date when it starts. tools/devtools/heavy_admission.py reads the same DIGI_HEAVY_SLOTS and default.
export const DEFAULT_HEAVY_SLOTS = 3;
export const heavySlots = (env = process.env) => {
  const n = Number.parseInt(env.DIGI_HEAVY_SLOTS ?? '', 10);
  return Number.isFinite(n) ? Math.max(1, n) : DEFAULT_HEAVY_SLOTS;
};
export const heavyJobShare = (work, env = process.env) =>
  clamp(Math.floor(work / heavySlots(env)), Math.min(JOB_FLOOR, work), work);

// `DIGI_JOBS` (the launcher sets it from its budget, or the user) wins; without it a build takes its slot's share of the cores.
export const compileJobs = (cores = availableParallelism(), env = process.env) => {
  const set = Number.parseInt(env.DIGI_JOBS ?? '', 10);
  return Number.isFinite(set) && set >= 1 ? set : Math.max(1, Math.floor(cores / benchSlots(env)));
};
