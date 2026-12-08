// The decision logic of a gate that runs its host chain and its device command at once: the device work starts with the host
// work, and the first host failure cancels it. No process handling lives here; gate.mjs passes the chains in.

import { FAILED_TASK_LINE } from './failures.mjs';

// A line that says a task failed: the compactor's own line (what the host chain prints through nx.mjs) or Nx's raw tick when the
// output style is not compact.
const RAW_TICK = /^(?:\[\w+\]\s+)?(✖|✘|✗|×)\s+nx run \S+/;
export const FAILED_TASK_TICK = { test: (line) => FAILED_TASK_LINE.test(line) || RAW_TICK.test(line) };

// Runs the commands of a chain one after the other and stops after the first that failed (a status, or a failed read audit); the later
// commands (the cached Rust tests) would only add output to a failed run. Resolves to the results of the commands that ran.
export async function runChain(commands, run) {
  const done = [];
  for (const command of commands) {
    const result = await run(command);
    done.push(result);
    if (result.status !== 0 || result.auditFailed) break;
  }
  return done;
}

// host(onTaskFailed) runs the host chain and resolves to its results; it calls onTaskFailed as soon as one task fails.
// device(signal) runs the device chain and resolves to its result; it must stop when the signal aborts. A device chain whose signal is
// already aborted is not started. Resolves to { host, device, cancelled }: `cancelled` is true when the cancellation reached a
// running or not yet started device chain. When either chain throws, the device chain is cancelled and awaited before the error
// is rethrown, so no device process outlives the gate.
export async function runOverlapped({ host, device }) {
  const controller = new AbortController();
  const cancel = () => controller.abort();
  const hostRun = Promise.resolve()
    .then(() => host(cancel))
    .then((result) => {
      if (result.some((r) => r.status !== 0 || r.auditFailed)) cancel();
      return result;
    });
  const deviceRun = Promise.resolve().then(() => device(controller.signal));
  try {
    const [hostResults, deviceResult] = await Promise.all([hostRun, deviceRun]);
    const cancelled = controller.signal.aborted && Boolean(deviceResult?.cancelled);
    return { host: hostResults, device: deviceResult, cancelled };
  } catch (error) {
    cancel();
    await Promise.allSettled([hostRun, deviceRun]);
    throw error;
  }
}

// The exit status and the lines to print after a run: the host failure first; a cancelled device part is said to be cancelled and its
// own status is not a failure of its own.
export function overlapOutcome({ host, device, cancelled }) {
  const lines = [];
  const hostBad = host.find((r) => r.status !== 0);
  if (hostBad) {
    lines.push('gate: a host task failed');
    if (cancelled)
      lines.push('gate: the device part was cancelled because of the host failure; its results are incomplete');
    return { code: hostBad.status ?? 1, lines };
  }
  if (host.some((r) => r.auditFailed)) return { code: 1, lines };
  if (device && device.status !== 0) return { code: device.status ?? 1, lines };
  if (device?.auditFailed) return { code: 1, lines };
  return { code: 0, lines };
}

// How the device command runs next to the host chain. Both chains need the same prerequisite targets (daemons, CLIs, images), so the
// device command's dependency closure is built first, once (`prebuild`, a run of `test-subset.mjs --prebuild`). The device run keeps its
// dependencies in its graph (no --exclude-deps), so `dependentTasksOutputFiles` in its keys resolves as in a plain run: cacheable
// dependencies restore from the prebuild's cache entries, and `daemons` (cache: false) runs only there. The host chain keeps
// --exclude-deps. `serial` (DIGI_GATE_SERIAL=1) runs the chains one after the other, with no prebuild. `ownedCommand` is [file, args].
export function overlapPlan(ownedCommand, env = {}) {
  const serial = env.DIGI_GATE_SERIAL === '1';
  const [file, args] = ownedCommand;
  if (serial) return { serial, prebuild: undefined, device: ownedCommand };
  // without --run (explain) the prebuild only prints its Nx runs
  const prebuild = [
    file,
    args.includes('--run')
      ? args.flatMap((a) => (a === '--run' ? ['--prebuild', '--run'] : [a]))
      : [...args, '--prebuild'],
  ];
  return { serial, prebuild, device: ownedCommand };
}

// prebuild() resolves to a result with a status. When it failed, the device chain is not started and the host chain runs alone; the
// failed prebuild counts as a host failure (it is the first entry of `host`). Otherwise the chains overlap as in runOverlapped.
export async function runWithPrebuild({ prebuild, host, device }) {
  const built = await prebuild();
  if (built.status !== 0) {
    const hostResults = await host(() => {});
    return { host: [built, ...hostResults], device: undefined, cancelled: false, prebuildFailed: true };
  }
  return runOverlapped({ host, device });
}
