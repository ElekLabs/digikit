// The decision logic of the gate's chains: the host chain first, then the device command, one after the other. No process handling
// lives here; gate.mjs passes the commands in.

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

// The exit status and the lines to print after a run. `host`: the results of the host chain; `device`: the result of the device
// command, undefined when it did not run; `hasDevice`: the gate has a device command at all.
export function chainOutcome({ host, device, hasDevice }) {
  const hostBad = host.find((r) => r.status !== 0);
  if (hostBad) {
    const lines = ['gate: a host task failed'];
    if (hasDevice && device === undefined) lines.push('gate: the device part did not run because of the host failure');
    return { code: hostBad.status ?? 1, lines };
  }
  if (host.some((r) => r.auditFailed)) return { code: 1, lines: [] };
  if (device && device.status !== 0) return { code: device.status ?? 1, lines: [] };
  if (device?.auditFailed) return { code: 1, lines: [] };
  return { code: 0, lines: [] };
}
