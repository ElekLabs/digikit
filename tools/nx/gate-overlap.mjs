// The decision logic of a gate that runs its host chain and its device command at once: the device work starts with the host
// work and runs to its end whatever the host chain does (a host failure never stops it; tasks the device part finished are cached, so
// stopping it would only make a later gate redo them). Only a throw (a command that cannot start) or a failed prebuild stops it.
// No process handling lives here; gate.mjs passes the chains in.

// A finished task line of the compactor (or Nx's raw tick): `✔ project:target ...` or `✖ project:target ...`.
const TASK_LINE = /^(?:\[\w+\]\s+)?(✔|✖|✘|✗|×)\s+(?:nx run )?(\S+:\S+)/;

// Counts the tasks one part reports: { ok, failed: [ids] }. Feed it every output line of the part.
export const newTally = () => ({ ok: 0, failed: [] });
export function tallyLine(tally, line) {
  const m = TASK_LINE.exec(line);
  // The rerun line under a failure block belongs to the task that failed last.
  if (!m && /^\s+rerun only these/.test(line)) (tally.rerun ??= {})[tally.failed.at(-1)] = line;
  if (!m) return;
  if (m[1] === '✔') tally.ok++;
  else if (!tally.failed.includes(m[2])) tally.failed.push(m[2]);
}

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

// host() runs the host chain and resolves to its results. device(signal) runs the device chain and resolves to its result; it must
// stop when the signal aborts. A host failure does not abort the signal: the device chain runs to its end. Resolves to
// { host, device, cancelled }: `cancelled` is true when the signal reached a running or not yet started device chain. When either
// chain throws, the device chain is cancelled and awaited before the error is rethrown, so no device process outlives the gate.
export async function runOverlapped({ host, device }) {
  const controller = new AbortController();
  const cancel = () => controller.abort();
  const hostRun = Promise.resolve().then(() => host());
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

// The exit status and the lines to print after a run. Each part is reported on its own ("host: N ok, M failed (list)", the same for the
// device part, from the task tallies when given), and a red gate says which part made it red: a host failure with a green device part
// says the device part is done and only a host rerun is needed. The status is the host failure first, then the device failure.
export function overlapOutcome({ host, device, cancelled, hostTally, deviceTally }) {
  const lines = [];
  const part = (name, tally) =>
    tally
      ? `gate: ${name}: ${tally.ok} ok, ${tally.failed.length} failed${tally.failed.length ? ` (${tally.failed.join(', ')})` : ''}`
      : undefined;
  const hostBad = host.find((r) => r.status !== 0);
  const hostRed = Boolean(hostBad) || host.some((r) => r.auditFailed);
  const deviceRed = Boolean(device) && (device.status !== 0 || Boolean(device.auditFailed));
  if (hostRed || deviceRed) {
    for (const l of [part('host', hostTally), part('device', deviceTally)]) if (l) lines.push(l);
    if (hostBad) lines.push('gate: a host task failed');
    if (cancelled) lines.push('gate: the device part was cancelled; its results are incomplete');
    if (hostRed && device && !deviceRed && !cancelled)
      lines.push(
        'gate: red because of the host part only; the device part is green and its results are cached. After a host-only fix rerun the host part: node tools/nx/gate.mjs --level test',
      );
    else if (hostRed && deviceRed) lines.push('gate: red in both parts');
    else if (deviceRed) lines.push('gate: red because of the device part only; the host part is green');
  }
  if (hostBad) return { code: hostBad.status ?? 1, lines };
  if (hostRed) return { code: 1, lines };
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
    const hostResults = await host();
    return { host: [built, ...hostResults], device: undefined, cancelled: false, prebuildFailed: true };
  }
  return runOverlapped({ host, device });
}
