import path from 'node:path';
import { DEBUG_MODULE, LogCheck, mergeReports, reportLines, type LogMemory, type LogReport } from '@digi/dk-session';
import type { StepDef } from '@digi/workbench-core/calibration/steps.ts';
import { hasDsp, hasPeerAudio, type Device } from '../firmware-inputs.ts';
import { DEFAULT_DSP, type EmulatorDsp } from '../emulator/dsp-mode.ts';
import { rigPlan } from '../emulator/devices.ts';
import { emptyBaselineCoupled, type DspMode } from '../session-policy.ts';
import type { ModuleManifest } from '../emulator/module-manifests.ts';
import { digestOf, packCard, parseStoreEntry, type CardPlan, type PackIo } from './card.ts';
import type { DevEmu } from './emu.ts';
import { readState, stateOfBoot, writeState, type DevState, type KeptIo } from './kept.ts';
import { buildStale, reloadKept, type BuildIo, type ReloadOutcome } from './reload.ts';
import type { DeviceReport } from './report.ts';
import { resolveTarget, type DevRequest } from './request.ts';
import { runSteps } from './steps.ts';

/** What booting a daemon takes. */
export interface BootArgs {
  request: DevRequest;
  dsp: DspMode;
  runDir: string;
  patchSet: string;
  /** The card image the daemon boots on (built from the plan). */
  cardImage: string;
}

/** Everything the loop does to the world, so the tests run it against fakes. */
export interface DevIo extends KeptIo, BuildIo, PackIo {
  manifest(id: string): ModuleManifest;
  patchSets(device: Device): Readonly<Record<string, readonly string[]>>;
  closure(roots: readonly string[]): string[];
  /** The run directory of a request in this mode (its name carries the key of the daemon binary). */
  runDirFor(request: DevRequest, dsp: DspMode): string;
  /** A temporary directory for the packed files of this call. */
  workDir(runDir: string): string;
  lock(runDir: string, onWait: () => void): Promise<() => void>;
  /** The emulator in RUNDIR, or undefined when none answers. */
  attach(runDir: string, request: DevRequest, dsp: DspMode): Promise<DevEmu | undefined>;
  boot(args: BootArgs): Promise<DevEmu>;
  buildCard(device: Device, plan: CardPlan): Promise<string>;
  /** Where a daemon of RUNDIR keeps the position of its log between two calls. */
  logMemory(runDir: string): LogMemory;
  /** Write the decoded events of a call to FILE (nothing when it read none); the file written or undefined. */
  saveLog(report: LogReport, file: string): string | undefined;
  now(): number;
  log(line: string): void;
}

export interface RunOptions {
  /** `--boot`: stop a kept daemon and start from a clean boot. */
  boot?: boolean;
  /** `--require-fresh`: refuse, before anything is built or changed, when a daemon already answers in the run directory (the caller must own the daemon it starts). */
  requireFresh?: boolean;
  /** `--expect-log`: the log kinds whose errors do not fail the call (packages/dk-session/src/log-check.ts). */
  expect?: ReadonlySet<string>;
  /** `--dsp`: the DSP mode; absent is `DEFAULT_DSP`; a device with no DSP of any kind refuses it and boots cold. */
  dsp?: EmulatorDsp;
  /** `--why`: the reason given for `--dsp sharc`, kept in the report. */
  why?: string;
  /** The key script (steps of `--keys`). */
  steps: StepDef[];
  /** Where `shot` steps write `<out>/<device>/NAME.png`. */
  out: string;
}

/** The status of a running daemon must agree with the mode the manifests ask for. */
export function assertDspMode(status: { dsp?: string; audio?: unknown }, dsp: DspMode): void {
  // a cold daemon reports the device's own DSP kind (a peer DSP says "peer", with audio of its own), not a mode: it only must not run the SHARC
  const agrees = dsp === 'cold' ? status.dsp !== 'sharc' : emptyBaselineCoupled(dsp, status);
  if (!agrees)
    throw new Error(`expected DSP ${dsp}, got dsp=${JSON.stringify(status.dsp)}, audio=${status.audio != null}`);
}

/**
 * The card modules of a request with the debug module: the runtime's log, PEEK and the log check exist only while it is loaded, so every call has it unless the
 * target or a `--store` entry already names it.
 */
export function withDebugModule(cardModules: readonly string[], store: readonly string[]): string[] {
  const named = [...cardModules, ...store.map(parseStoreEntry).flatMap((e) => (e.kind === 'module' ? [e.id] : []))];
  return named.includes(DEBUG_MODULE) ? [...cardModules] : [...cardModules, DEBUG_MODULE];
}

/** Ids of every module a request builds: the closure of the base set, the card modules and the store modules. */
function moduleIds(io: DevIo, roots: readonly string[], cardModules: string[], store: string[]): string[] {
  const stored = store.map(parseStoreEntry).flatMap((e) => (e.kind === 'module' ? [e.id] : []));
  return io.closure([...roots, ...cardModules, ...stored]);
}

/**
 * One device of a call: build what changed, bring a kept daemon (or a new one) to it, play the key script and report. The kept daemon outlives the call
 * (it ends by itself after its idle time, or by `--stop`); a second call finds it by the run directory and reloads instead of booting.
 */
export async function runDevice(request: DevRequest, options: RunOptions, io: DevIo): Promise<DeviceReport> {
  const t0 = io.now();
  const resolved = resolveTarget(request.target, io.patchSets(request.device), io.manifest, io.closure);
  const store = request.store;
  const cardModules = withDebugModule(resolved.cardModules, store);
  if (options.dsp && !hasDsp(request.device) && !hasPeerAudio(request.device))
    throw new Error(`--dsp ${options.dsp}: ${request.device} has no DSP; it boots cold`);
  // the mode asked for, else the default; `rigPlan` is the one mapping (a peer-CPU device runs `sharc` as its peer program, `cold`)
  const dsp = rigPlan(request.device, { dsp: options.dsp }).dsp ?? DEFAULT_DSP;
  io.log(`${request.device}: DSP ${dsp}${options.why ? ` (${options.why})` : ''}`);
  const runDir = io.runDirFor(request, dsp);
  if (options.requireFresh && (await io.answers(runDir)))
    throw new Error(`a daemon already answers in ${runDir}; it is not this call's, so --require-fresh stops here`);
  const ids = moduleIds(io, resolved.patchSet.roots, cardModules, store);
  const rebuilt = await buildStale(io, new Map(ids.map((id) => [id, io.manifest(id).dir])));
  const tBuilt = io.now();
  const unlock = await io.lock(runDir, () => io.log(`Waiting for another dk:dev call in ${path.basename(runDir)}...`));
  let emu: DevEmu | undefined;
  let check: LogCheck | undefined;
  // the report of a check that ended before the call did (a kept daemon stopped for a boot): its errors count for the call
  let earlier: LogReport | undefined;
  const checkOf = (e: DevEmu) =>
    new LogCheck({
      source: e.log,
      memory: io.logMemory(runDir),
      clock: e.clock,
      expect: options.expect,
      required: true,
    });
  try {
    const work = io.workDir(runDir);
    const plan = await packCard(
      io,
      request.device,
      { cardModules, store: store.map(parseStoreEntry), trace: request.trace },
      work,
    );
    const wanted = digestOf(plan);
    const tCard = io.now();
    let outcome: ReloadOutcome | undefined;
    let fellBack: string | undefined;
    let startedDaemon = false;
    let state: DevState | undefined = readState(runDir);
    emu = options.boot ? undefined : await io.attach(runDir, request, dsp);
    if (emu) {
      assertDspMode(await emu.status(), dsp);
      check = checkOf(emu);
      await check.begin();
      const kept = await reloadKept(emu, plan, wanted, state);
      state = kept.state;
      outcome = kept.outcome;
      if (outcome.needBoot) {
        // Ownership rule: a daemon is stopped here only when it is the kept daemon of this very request (the run directory name carries its target, device,
        // mode and binary key). Another daemon is never reached from here; a caller that must own its daemon passes requireFresh and is refused above.
        fellBack = outcome.needBoot;
        // what the old daemon's log said (the crash that made the reload fall back) is read before it goes
        earlier = await check.end();
        for (const line of reportLines(earlier)) io.log(line);
        await emu.stop();
        emu = undefined;
        check = undefined;
      } else if (state) writeState(runDir, state);
    }
    const tReloaded = io.now();
    if (!emu) {
      if (options.boot && (await io.answers(runDir))) await io.quit(runDir);
      const cardImage = await io.buildCard(request.device, plan);
      emu = await io.boot({ request, dsp, runDir, patchSet: resolved.patchSet.name, cardImage });
      assertDspMode(await emu.status(), dsp);
      check = checkOf(emu);
      await check.begin({ fromBoot: true });
      writeState(runDir, stateOfBoot(wanted));
      startedDaemon = true;
      outcome = {
        path: 'boot',
        ...(options.boot
          ? { reason: 'boot forced (--boot)' }
          : fellBack === undefined
            ? { reason: 'no kept daemon' }
            : {}),
      };
      if (options.boot) fellBack = undefined;
    }
    const tStarted = io.now();
    const arena = await emu.arena();
    const out = path.join(options.out, request.device);
    const steps = await runSteps(emu, options.steps, out);
    const tSteps = io.now();
    const final = await check!.end();
    const log = earlier ? mergeReports(earlier, final) : final;
    const logFile = io.saveLog(log, path.join(out, 'log.txt'));
    const s = (a: number, b: number) => Math.round((b - a) / 10) / 100;
    return {
      device: request.device,
      dsp,
      ...(options.why ? { why: options.why } : {}),
      target: request.target,
      runDir,
      path: outcome!.path,
      ...(outcome!.reason ? { reason: outcome!.reason } : {}),
      ...(fellBack ? { fellBack } : {}),
      ...(outcome!.runtime ? { runtime: outcome!.runtime } : {}),
      ...(outcome!.modules ? { modules: outcome!.modules } : {}),
      rebuilt,
      startedDaemon,
      seconds: {
        build: s(t0, tBuilt),
        card: s(tBuilt, tCard),
        reload: s(tCard, tReloaded),
        start: s(tReloaded, tStarted),
        steps: s(tStarted, tSteps),
        total: s(t0, tSteps),
      },
      ...(arena ? { arena } : {}),
      log,
      ...(logFile ? { logFile } : {}),
      steps,
      out,
    };
  } catch (error) {
    // what the log says is the best lead to a failure: print it before the failure itself
    if (check) for (const line of reportLines(await check.end())) io.log(line);
    throw error;
  } finally {
    try {
      await emu?.detach();
    } finally {
      unlock();
    }
  }
}
