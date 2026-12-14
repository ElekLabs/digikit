// The one place that decides whether a task takes the machine-wide build lock (tools/devtools/benchlock.py) and builds the
// command that takes it. SHARC emulator tasks (tools/devtools/emu-slot.mjs, mode 'emulator'; zero and link tasks never call it) and cargo builds (tools/nx/rust-env.mjs,
// mode 'build') call it when they start, so a timed run that holds the lock exclusive (coupled_ab, PGO) makes them wait while
// lint, types and unit tests never do. A build holds one of the shared slots (DIGI_BENCH_SLOTS, default 4). An emulator task
// holds no counted slot (the emulator slots bound it): it waits while an exclusive holder exists, and an exclusive acquirer waits
// for it to finish. A caller that holds the lock already (DIGI_BENCH_SLOT=held: the scenario runner, coupled_ab, an outer task)
// needs nothing, so one process tree never asks twice. BENCHLOCK=0 disables the lock. A heavy run (the Nx launcher, tools/nx/nx.mjs) holds one of DIGI_HEAVY_SLOTS machine-wide slots, apart from the build slots.
import { isHeavyTarget } from './test-levels.mjs';

const MODE_FLAG = { build: '--shared', emulator: '--emulator', heavy: '--heavy' };

// `command` wrapped to run under the lock in `mode` ('build' | 'emulator' | 'heavy': a whole device or integration run, DIGI_HEAVY_SLOTS), labelled LABEL; undefined when no lock is needed (the
// caller runs the command itself). benchlock forwards a signal to the command's process group, so the lock is held while it runs.
export const benchlockCommand = (mode, label, command, env = process.env) => {
  const flag = MODE_FLAG[mode];
  if (!flag) throw new Error(`benchlock mode must be build, emulator or heavy, not ${mode}`);
  if (env.BENCHLOCK === '0') return undefined;
  // A heavy run is a class of its own (tools/devtools/heavy_admission.py): the build marker does not exempt it, and the heavy
  // marker (DIGI_HEAVY_HOLDER, checked by benchlock itself) exempts a nested one, so the builds inside it still take build slots.
  if (mode !== 'heavy' && env.DIGI_BENCH_SLOT === 'held') return undefined;
  return ['uv', 'run', 'python', '-m', 'tools.devtools.benchlock', 'run', flag, '--label', label, '--', ...command];
};

// Whether an Nx run of these targets is heavy: a target of the `integration` or `e2e` level (tools/nx/test-levels.mjs owns the
// levels) builds artifacts or boots firmware, per-file device runs and `-full`/`-all-modules` variants included. Unit, lint, type
// and format targets and runs of no known target take no heavy slot. `tags` are the tags every project of the run shares; `projects` the explicit projects of the run ('' when unnamed).
export const isHeavyRun = (targets, tags = [], projects = ['']) =>
  targets.some((target) => isHeavyTarget(target, tags, projects));
