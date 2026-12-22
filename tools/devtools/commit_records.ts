// The records one module committed, read from the emulated device: boot the patched runtime with the debug module and the module, wait for
// the runtime's `MODULE_COMMIT` event, read the record block it names and decode it with `patchkit records --json` and have `patchkit-tools records --problems` judge it.
//
//   node tools/devtools/commit_records.ts --device dn2|dt2 --module ID --dkm FILE.dkm --patchkit BIN --patchkit-tools BIN [--binary DIGI_EMUD]
//        [--debug-dkm FILE.dkm] [--service FILE.dks]... [--port FILE.dkport]... [--emulated-ms 60000]
//
// Prints one JSON object on stdout: { module, latched: [mask per machine], fxRows?: {paramRows, sendRows}, commit: {index, machineRows, paramRows, pageRows, addr, size}, records: {counts, params, ...}, problems: [what the owning services refuse] }.
// `module:check` (tools/patchkit/pk_modcheck.py) writes `[uses]` and the gallery params from it; conformance reads its cases from it.
// The event's encoding is isolated in `decodeCommitEvent` (packages/test-support/src/commit-records.ts).
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';
import {
  DkSession,
  EmuUsbTransport,
  RuntimeEvents,
  emulatedClock,
  emulatedProbe,
  poll,
  type EmuStatus,
} from '../../packages/dk-session/src/index.ts';
import { LOG_KIND } from '../../packages/dk-session/src/gen_proto.ts';
import { moduleStateText, stateModule } from '../../packages/dk-session/src/loads.ts';
import {
  committedRecords,
  decodeFxRowsEvent,
  recordProblems,
  type RecordsExec,
} from '../../packages/test-support/src/commit-records.ts';
import { emulatorClock } from '../../packages/test-support/src/emulated-clock.ts';
import { repoRoot, type Device } from '../../packages/test-support/src/firmware-inputs.ts';
import { Session } from '../../packages/test-support/src/device/session.ts';
import { SYSTEM_PACKAGE_PATH } from '../../packages/workbench-core/src/runtime/system-package.ts';

// stdout is the JSON result: the boot window wait of a session logs with console.info, which must go to stderr
console.info = console.error;

const FIRMWARE: Record<Exclude<Device, 'st'>, string> = { dt2: '1.17', dn2: '1.12' };

const { values } = parseArgs({
  options: {
    device: { type: 'string' },
    module: { type: 'string' },
    dkm: { type: 'string' },
    'debug-dkm': { type: 'string' },
    service: { type: 'string', multiple: true },
    port: { type: 'string', multiple: true },
    patchkit: { type: 'string' },
    'patchkit-tools': { type: 'string' },
    binary: { type: 'string' },
    'emulated-ms': { type: 'string', default: '60000' },
  },
});
const usage =
  'usage: commit_records.ts --device dn2|dt2 --module ID --dkm FILE.dkm --patchkit BIN --patchkit-tools BIN [--binary DIGI_EMUD] [--debug-dkm FILE.dkm] [--service FILE.dks]... [--port FILE.dkport]... [--emulated-ms N]';
if (
  (values.device !== 'dn2' && values.device !== 'dt2') ||
  !values.module ||
  !values.dkm ||
  !values.patchkit ||
  !values['patchkit-tools']
) {
  throw new Error(usage);
}
const device: Exclude<Device, 'st'> = values.device;

/** Runs the patchkit or patchkit-tools binary BIN with stdin input (this tool is no Nx task, so it spawns the binary itself). */
const patchkitExec =
  (bin: string): RecordsExec =>
  (args, { input }) =>
    new Promise((resolve, reject) => {
      const child = spawn(bin, args, { stdio: ['pipe', 'pipe', 'pipe'] });
      const out: Buffer[] = [];
      const err: Buffer[] = [];
      child.stdout.on('data', (b: Buffer) => out.push(b));
      child.stderr.on('data', (b: Buffer) => err.push(b));
      child.on('error', reject);
      child.on('close', (code) =>
        code === 0
          ? resolve({ stdout: Buffer.concat(out).toString('utf8') })
          : reject(new Error(`${bin} ${args.join(' ')} failed (${code}): ${Buffer.concat(err).toString('utf8')}`)),
      );
      child.stdin.end(input);
    });
const root = repoRoot();
const binary = values.binary ?? process.env[`DIGI_EMUD_${device.toUpperCase()}`];
if (!binary) throw new Error(`no daemon: pass --binary or set DIGI_EMUD_${device.toUpperCase()}`);
const debugDkm = values['debug-dkm'] ?? path.join(root, 'dist/modules', device, 'debug.dkm');
const systemPackage = path.join(root, 'dist/syspkg/runtime/system.dksp');
if (!fs.existsSync(systemPackage))
  throw new Error(`Missing ${systemPackage}. Run pnpm nx:pilot run core/runtime:package.`);
const samples = device === 'dt2' ? path.join(root, 'out/runs/patchkit/samples') : undefined;
const runDir = fs.mkdtempSync(path.join(root, 'out', `commit-records-${process.pid}-`));

let session: Session | undefined;
try {
  session = await Session.start({
    device,
    firmware: FIRMWARE[device],
    dsp: 'zero',
    binary,
    runDir,
    ...(samples ? { card: samples } : {}),
    runtime: { patchSet: 'emulator' },
  });
  const s = session;
  // a runtime session runs freely: the daemon advances emulated time by itself; the protocol waits count that emulated time
  const clock = emulatedClock(() => s.client.call<EmuStatus>('status'));
  const dk = new DkSession(new EmuUsbTransport((method, params) => s.client.call(method, params)), {
    clock,
    emulatedProbe: emulatedProbe(clock),
  });
  // the first boot: the runtime answers INFO once its protocol is up
  await poll(
    clock,
    () => dk.probe((q) => dk.info(q)),
    () => true,
    {
      withinMs: 120_000,
      message: 'runtime answers INFO',
      retry: true,
    },
  );
  // The fresh card can be core-only or carry a package from an older fixture. Use the package from this build before selecting modules.
  await dk.put(SYSTEM_PACKAGE_PATH, fs.readFileSync(systemPackage));
  const paths: string[] = [];
  for (const file of [debugDkm, values.dkm]) {
    const store = `modules/${path.basename(file)}`;
    await dk.put(store, fs.readFileSync(file));
    paths.push(store);
  }
  // the services the module needs (`--service`: packed files) and the port file of the firmware (`--port`): the runtime finds each by its folder at boot
  for (const file of values.service ?? []) await dk.put(`services/${path.basename(file)}`, fs.readFileSync(file));
  for (const file of values.port ?? []) await dk.put(`ports/${path.basename(file)}`, fs.readFileSync(file));
  await dk.select(paths);
  await dk.restart();
  await dk.waitForBoot();
  const events = new RuntimeEvents(dk, emulatorClock(s));
  await events.listen({ fromBoot: true });
  const modules = await dk.modules();
  const index = modules.find((m) => m.name === values.module)?.index;
  if (index === undefined) {
    // the runtime's own load record says why (state, code and plan detail), without the debug module's log
    const states = (await dk.loadStates()).map((m) => `${stateModule(m)}: ${moduleStateText(m) ?? m.state}`).join('; ');
    throw new Error(
      `${values.module} is not loaded: ${modules.map((m) => m.name).join(', ')} (load states: ${states})`,
    );
  }
  const event = await events.until('MODULE_COMMIT', (e) => e.args[0] === index, {
    withinMs: Number(values['emulated-ms']),
  });
  const { block, ...result } = await committedRecords(
    event,
    (addr) => s.client.memPeek(addr),
    patchkitExec(values.patchkit),
  );
  // what the owning services refuse in the block: `module:check` stops on it (tools/patchkit/pk_modcheck.py)
  const problems = await recordProblems(patchkitExec(values['patchkit-tools']), block);
  // the latch masks of the module's machines (the record block has no latched flag): one MODULE_LATCH event per machine that latches,
  // logged before the commit event; `latched[n]` is machine n's mask, bit w for its parameter word w
  const latchKind = (LOG_KIND as Record<string, number>).MODULE_LATCH;
  if (latchKind === undefined) throw new Error('the runtime has no MODULE_LATCH log kind');
  const latched: number[] = Array.from({ length: result.commit.machineRows }, () => 0);
  const log = await dk.readLog();
  for (const e of log) {
    const [owner, row, value] = e.args;
    if (e.kind === latchKind && owner === index && row !== undefined && value !== undefined && row < latched.length)
      latched[row] = value;
  }
  // the rows the module's effects take (`MODULE_FX_ROWS`, logged by the fx service in its declare pass; absent for a module without an effect page): they are not in the record block
  const fxKind = (LOG_KIND as Record<string, number>).MODULE_FX_ROWS;
  if (fxKind === undefined) throw new Error('the runtime has no MODULE_FX_ROWS log kind');
  const fx = log.map((e) => (e.kind === fxKind ? decodeFxRowsEvent(e) : null)).find((e) => e?.index === index);
  console.log(
    JSON.stringify(
      {
        module: values.module,
        latched,
        ...(fx ? { fxRows: { paramRows: fx.paramRows, sendRows: fx.sendRows } } : {}),
        ...result,
        problems,
      },
      null,
      2,
    ),
  );
} finally {
  await session?.close();
  fs.rmSync(runDir, { recursive: true, force: true });
}
