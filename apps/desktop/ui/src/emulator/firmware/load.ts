// Loading a card on the emulator: the controller's `firmware.load` as a typed result, then the Provisioner in the same job. It is the only code that
// starts an emulator image. The run's signal is honoured at every phase: an abort ends the load `cancelled`, before the load is issued (nothing
// started), by the controller's cancel once it is, and after it has run (the emulator then runs what loaded, and the caller lets it go).
import { untrack } from 'solid-js';
import { installsDefaults } from '@digi/workbench-core/firmware/default-modules-core.ts';
import { hasFirmwareRuntime } from '@digi/workbench-core/firmware/firmware-image.ts';
import type { EmuSource, Host } from '@digi/workbench-core/host/host.ts';
import type { WorkspaceResumePair } from '@digi/workbench-core/host/workspace.ts';
import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import { isCancelled } from '@digi/workbench-core/modules/backend.ts';
import type { RuntimeSnapshot, RuntimeUpdate } from '@digi/workbench-core/runtime/runtime.ts';
import type { ConnectionApp } from '@digi/workbench-core/transfer/connection-state.ts';
import { EMULATOR_NO_RUNTIME, type TargetApp } from '@digi/workbench-core/transfer/target.ts';
import { booting as startBoot, bootingScreen, type Booting } from '../../startup/boot-core';
import { failureEntry, firmwareEntry } from '../../log/log-core';
import type { LogWriter } from '../../log/log';
import type { SessionRuntime } from '../session';
import { imageChanged } from '../../workspace/workspace-failure';
import { resumeLine, resumeOutcome, type ColdBoot, type ResumeFacts, type ResumeOutcome } from '../resume';
import type { FirmwareBuildInfo } from './build-info';
import type { Setup } from './provision';
import type { RunStateOwner, SetupResult } from '../run-state';
import type { FirmwareSource } from './source';
import type { StatusMessage } from '../../shell/status-message';
import { errorText } from '@digi/error-text';

/**
 * What the controller loads for the emulator: derived by the emulator target at each boot (from the document for the workspace's card), so a
 * first boot and a reload are the same call. Firmware keeps no copy of it.
 */
export interface LoadSpec {
  path: string;
  /** The working card the emulator runs. None: it runs the card its launcher gave it. */
  card: string | undefined;
  runtime: boolean;
  dsp: boolean;
  sourceSha256?: string;
  imageSha256?: string;
  /** The caller starts again without the pin when the patched image differs: that refusal is a step of the start, not a failure. */
  retriesUnpinned?: boolean;
  /** The saved running state as plain files, offered to the load when the document restores it. */
  resumePair?: WorkspaceResumePair;
  /** Boot without restoring the checkpoint, and why; none: the load may restore it. */
  cold?: ColdBoot;
  /** What the card adds to a load: whether it is set up, and what its document says of the saved running state. */
  workspace: {
    /** The card was never set up: the defaults are installed after the boot, and the result says so (`installed`). */
    needsSetUp: boolean;
    /** What the workspace's document says about its saved running state, as it was when the spec was made (for the Log line). */
    resume: ResumeFacts | undefined;
  };
}

/**
 * How a load ended: the emulator runs the card (`outcome`: whether it resumed the workspace's checkpoint, and why not when it did not; `setup`: how the install after the boot ended: the
 * defaults went on the card (`installed`), or a part could not be installed and the emulator runs without it (`failed`, with what and why)), the run's signal stopped it, or the controller refused it (`reason` when it said why): nothing was booted. A setup that failed after the boot is `running`, never `refused`.
 * `outcome` is also on a stop or refusal that came after the boot ran: the boot happened and the owner acts on how it started even when the install
 * after it did not finish. What the owner does with them (the setup record, the cold notice, the stale record of a checkpoint, the modules' verdict) is the owner's.
 * `started`: the stop came after the controller had loaded the image, so the emulator runs it (the caller lets it go); otherwise nothing started.
 */
export type LoadResult =
  | { kind: 'running'; outcome: ResumeOutcome; setup: SetupResult }
  | { kind: 'cancelled'; started: boolean; outcome?: ResumeOutcome }
  | { kind: 'refused'; reason: string | undefined; outcome?: ResumeOutcome };

const cancelled = (started = false): Extract<LoadResult, { kind: 'cancelled' }> => ({ kind: 'cancelled', started });

/** What the controller's load came to: the emulator runs the image (`booted`; what follows is `afterBoot`), or the load's final result. */
type Boot = Exclude<LoadResult, { kind: 'running' }> | { kind: 'booted' };

export interface LoadDeps {
  emu: Pick<Host['emu'], 'setSource'>;
  /** The app's lifetime. */
  signal: AbortSignal;
  runtime(): Pick<SessionRuntime, 'loadPath' | 'cancelJob'> | undefined;
  target: Pick<TargetApp, 'target' | 'emulatorRuntime'>;
  connection: Pick<ConnectionApp, 'noteConnection'>;
  logWriter: Pick<LogWriter, 'logInput'>;
  source: Pick<FirmwareSource, 'loaded'>;
  buildInfo: Pick<FirmwareBuildInfo, 'info' | 'refresh' | 'forgetFlash' | 'unknown'>;
  provisioning: {
    setup(setup: Setup, run: AbortSignal, job: JobHandle): Promise<SetupResult | 'cancelled'>;
  };
  /** The image that boots, and the one whose load failed (the header shows them in place of a status). */
  setBooting(booting: Booting | undefined): void;
  setFailed(failed: Booting | undefined): void;
  /** What the emulator reports: the status of a snapshot, the one a load starts from, and the pause it ends. */
  status(): RuntimeSnapshot['status'] | undefined;
  update(event: RuntimeUpdate): void;
  /** What the emulator is doing: a load begins (`booting`) and its setup ends (`finishSetup`). */
  run: Pick<RunStateOwner, 'booting' | 'finishSetup'>;
  /** A load ended without a boot: the run state becomes what the controller runs now (`firmware.ts`). */
  reconcile(): Promise<void>;
  unpause(): void;
  generation(): number;
  nextGeneration(): void;
  /** The package needs the system package source; the defaults need the ticked ids. */
  hasPackageSource: boolean;
  ticked(device: string): string[];
  releaseHeldKeys(): void;
  setError(error: string): void;
  message: Pick<StatusMessage, 'confirm' | 'clear'>;
  resetHealth(): void;
  bumpCardRefresh(): void;
  refreshCardAfterQuietPeriod(): void;
}

export function createFirmwareLoad(deps: LoadDeps) {
  const { signal, source, buildInfo, provisioning } = deps;
  const { logInput } = deps.logWriter;
  const cancelControllerJob = () => void deps.runtime()?.cancelJob?.();

  /** The controller's `firmware.load` of one card. From the moment it is issued an abort of the run asks the controller to cancel its job. */
  async function controllerLoad(spec: LoadSpec, file: EmuSource | null, run: AbortSignal): Promise<Boot> {
    const r = deps.runtime();
    if (!r?.loadPath) return { kind: 'refused', reason: undefined };
    const stopped = () => signal.aborted || run.aborted;
    if (stopped()) return cancelled();
    const name = file?.name ?? spec.path;
    const starting = startBoot(name, file?.device ?? undefined);
    deps.releaseHeldKeys();
    deps.nextGeneration();
    deps.setError('');
    deps.run.booting();
    buildInfo.unknown();
    // a boot or reset of the emulator: the indicator asks again
    if (deps.target.target().kind === 'emulator') deps.connection.noteConnection({ type: 'target' });
    deps.message.clear();
    deps.setBooting(starting);
    logInput({ source: 'firmware', level: 'info', text: bootingScreen(starting) });
    deps.setFailed(undefined);
    deps.resetHealth();
    const began = performance.now();
    run.addEventListener('abort', cancelControllerJob, { once: true });
    const recovers = spec.retriesUnpinned ? (e: unknown) => imageChanged(errorText(e)) : undefined;
    try {
      // The controller applies these choices using the new image's device data.
      const snapshot = await r.loadPath(spec.path, {
        runtime: spec.runtime,
        dsp: spec.dsp,
        card: spec.card,
        sourceSha256: spec.sourceSha256,
        imageSha256: spec.imageSha256,
        resumePair: spec.resumePair,
        recovers,
        ...(spec.cold ? { start: 'cold' as const } : {}),
      });
      if (signal.aborted) return cancelled();
      // the controller has loaded it: the emulator runs it, whatever the run says next
      deps.update({ type: 'snapshot', snapshot });
      deps.unpause();
      buildInfo.forgetFlash(); // Open/Reload replaces the running image from the selected startup file.
      await buildInfo.refresh(true);
      if (signal.aborted) return cancelled();
      if (deps.target.target().kind === 'emulator' && deps.target.emulatorRuntime() === 'no')
        deps.connection.noteConnection({ type: 'noruntime', reason: EMULATOR_NO_RUNTIME });
      const s = deps.status();
      if (s)
        logInput(
          firmwareEntry({
            name,
            device: s.device,
            version: s.version,
            patch: buildInfo.info()?.runtime,
            ms: performance.now() - began,
          }),
        );
      // another firmware may be another device: its card folder and its memory (the runtime needs a moment to load its modules)
      deps.bumpCardRefresh();
      deps.refreshCardAfterQuietPeriod();
      // whether the checkpoint was used is read from the controller's report by `load`, which answers it
      return stopped() ? cancelled(true) : { kind: 'booted' };
    } catch (e) {
      if (signal.aborted) return cancelled();
      if (isCancelled(e) || isCancelled((e as { cause?: unknown })?.cause)) {
        await deps.reconcile();
        deps.message.confirm(`Load of ${name} cancelled.`);
        logInput({ source: 'firmware', level: 'info', text: `loading ${name} cancelled` });
        if (deps.status()) await buildInfo.refresh();
        return cancelled();
      }
      const detail = errorText(e);
      // the load did not boot: the controller may run the image it loaded, the one it restored, or nothing; the run state is what it reports
      await deps.reconcile();
      if (recovers?.(e)) {
        const text = 'The runtime changed since the workspace was saved: starting without its checkpoint.';
        logInput({ source: 'firmware', level: 'info', text });
        return { kind: 'refused', reason: detail };
      }
      deps.setFailed(starting);
      logInput(failureEntry('firmware', `loading ${name}`, detail));
      if (deps.status()) await buildInfo.refresh(); // A refused load can restore the previous live session.
      return { kind: 'refused', reason: detail };
    } finally {
      run.removeEventListener('abort', cancelControllerJob);
      if (!signal.aborted) deps.setBooting(undefined);
    }
  }

  /**
   * Load a card on the emulator, inside `job` (the boot step's own job, opened by the session). The controller reads `spec.path`; what a reload,
   * a cold boot and a first boot differ in is in the spec. The run's `signal` stops it at any phase.
   */
  async function load(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }): Promise<LoadResult> {
    const stopped = () => signal.aborted || run.signal.aborted;
    if (stopped()) return cancelled();
    const file = await deps.emu.setSource(spec.path);
    if (stopped()) return cancelled();
    source.loaded(file);
    const rBeforeLoad = deps.runtime();
    const result = await untrack(() => controllerLoad(spec, file, run.signal));
    if (result.kind !== 'booted') return result;
    return afterBoot(spec, why, run, rBeforeLoad);
  }

  /**
   * What follows a boot that ended in a running emulator, whoever started it: the resume line, the Provisioner (the package, the defaults
   * of a card not yet set up), the contract check. `load` runs it after its own boot, `takeOver` after one an earlier page left. `runtime`: the
   * runtime the boot was made on.
   */
  async function afterBoot(
    spec: LoadSpec,
    why: string,
    run: { job: JobHandle; signal: AbortSignal },
    runtime: ReturnType<LoadDeps['runtime']>,
  ): Promise<LoadResult> {
    const stopped = () => signal.aborted || run.signal.aborted;
    deps.message.confirm(`${why} ${new Date().toLocaleTimeString()}`);
    const outcome = resumeOutcome({
      cold: spec.cold,
      facts: spec.workspace.resume,
      loaded: buildInfo.info()?.runtime?.resume,
    });
    logInput({ source: 'firmware', level: 'info', text: resumeLine(outcome) });
    let setup: SetupResult = 'done';
    // what the Provisioner does after the boot: the package for a patched image this workbench booted, the defaults for a runtime of its own boot
    const device = deps.status()?.device;
    const active = buildInfo.info();
    if (device && active && hasFirmwareRuntime(active) && !stopped()) {
      const wantsPackage = !spec.imageSha256 && !!active.runtime?.patched && deps.hasPackageSource;
      // the defaults go on a card that was never set up, once: a set-up card keeps what it has
      const wantsDefaults = spec.runtime && spec.workspace.needsSetUp && installsDefaults(deps.ticked(device));
      if (wantsPackage || wantsDefaults) {
        const done = await provisioning.setup(
          {
            device,
            imageId: active.runtime?.image_id,
            runtime,
            generation: deps.generation(),
            package: wantsPackage,
            defaults: wantsDefaults,
          },
          run.signal,
          run.job,
        );
        if (done === 'cancelled') return { ...cancelled(true), outcome };
        // a setup that failed leaves the emulator running without it (the runtime's core-only mode): the result carries what and why
        setup = done;
      }
    }
    if (stopped()) return { ...cancelled(true), outcome };
    deps.run.finishSetup(setup);
    return { kind: 'running', outcome, setup };
  }

  /**
   * The emulator runs a boot of `spec`'s card that an earlier page started and the controller has finished (the page has joined its session): read
   * what it booted, then do what a boot of our own does after it.
   */
  async function takeOver(
    spec: LoadSpec,
    why: string,
    run: { job: JobHandle; signal: AbortSignal },
  ): Promise<LoadResult> {
    await buildInfo.refresh(true);
    if (signal.aborted || run.signal.aborted) return cancelled(true);
    return afterBoot(spec, why, run, deps.runtime());
  }

  return { load, takeOver };
}

export type FirmwareLoad = ReturnType<typeof createFirmwareLoad>;
