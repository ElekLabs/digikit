// The one place that decides whether a task takes a shared slot of the machine-wide build lock (tools/devtools/benchlock.py),
// and the command prefix that takes it. Emulator tasks (tools/devtools/emu-slot.mjs) and cargo builds (tools/nx/rust-env.mjs)
// call it when they start, so a timed run that holds the lock exclusive (coupled_ab, PGO) makes them wait while lint, types and
// unit tests never do. A caller that holds the lock already (DIGI_BENCH_SLOT=held: the scenario runner, coupled_ab, an outer
// task) passes through, so one process tree never asks for a second slot. BENCHLOCK=0 disables the lock.
export const needsBenchlock = (env = process.env) => env.BENCHLOCK !== '0' && env.DIGI_BENCH_SLOT !== 'held';

// `command` run under a shared slot, labelled LABEL; the command itself when no slot is needed.
export const underBenchlock = (label, command, env = process.env) =>
  needsBenchlock(env)
    ? ['uv', 'run', 'python', '-m', 'tools.devtools.benchlock', 'run', '--shared', '--label', label, '--', ...command]
    : command;
