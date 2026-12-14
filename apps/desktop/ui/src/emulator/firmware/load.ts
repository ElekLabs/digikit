// Loading a card on the emulator: the controller's `firmware.load` as a typed result, then the Provisioner in the same job. It is the only code that
// starts an emulator image. The run's signal is honoured at every phase: an abort ends the load `cancelled`, before the load is issued (nothing
// started), by the controller's cancel once it is, and after it has run (the emulator then runs what loaded, and the caller lets it go).
import { untrack } from 'solid-js';
import type { ModuleState } from '@digi/dk-session';
import { hasFirmwareRuntime } from '@digi/workbench-core/firmware/firmware-image.ts';
import type { EmuSource, Host } from '@digi/workbench-core/host/host.ts';
import type { WorkspaceResumePair } from '@digi/workbench-core/host/workspace.ts';
import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import { isCancelled } from '@digi/workbench-core/modules/backend.ts';
import type { RuntimeSnapshot, RuntimeUpdate } from '@digi/workbench-core/runtime/runtime.ts';
import type { ConnectionApp } from '@digi/workbench-core/transfer/connection-state.ts';
import { EMULATOR_NO_RUNTIME, type TargetApp } from '@digi/workbench-core/transfer/target.ts';
import { booting as startBoot, bootingScreen, loadFailure, type Booting } from '../../startup/boot-core';
import { failureEntry, firmwareEntry } from '../../log/log-core';
import type { LogWriter } from '../../log/log';
import type { SessionRuntime } from '../session';
import { coldNotice, resumeLine, resumeOutcome, type ResumeFacts } from '../resume';
import type { FirmwareBuildInfo } from './build-info';
import type { Provisioned, Setup } from './provision';
import type { FirmwareSource } from './source';

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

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
  /** The saved running state as plain files, offered to the load when the document restores it. */
  resumePair?: WorkspaceResumePair;
  /** Boot without restoring the checkpoint (the document does not restore it, or a Cold Boot). */
  cold: boolean;
  /** What the card adds to a load: its defaults, its checkpoint and its saved running state. */
  workspace: {
    /** The card was never set up: the defaults are installed once, and the document records it. */
    needsSetUp: boolean;
    /** The defaults went on the card: the document records its setup. */
    setUpDone(): void;
    /** The card's checkpoint was not used: forget the saved running state (the controller dropped its name from the card). */
    dropResume(): Promise<void>;
    /** What the workspace's document says about its saved running state, as it is now (read at each load, for the Log line). */
    resume(): ResumeFacts | undefined;
    /** A line for the notice strip when a workspace that saved its running state started cold (and why); none clears it. */
    coldNotice(text: string | undefined): void;
    /** The runtime's load codes of the boot, read once it ran: the workspace sees what it refused. Never called for a boot that was replaced. */
    modulesReported(states: ModuleState[]): void;
  };
}

/**
 * How a load ended: the emulator runs the card (`resumed`: from the workspace's checkpoint, not a cold boot), the run's signal stopped it, or the controller refused it (`reason` when it said why).
 * `started`: the stop came after the controller had loaded the image, so the emulator runs it (the caller lets it go); otherwise nothing started.
 */
export type LoadResult =
  | { kind: 'running'; resumed: boolean }
  | { kind: 'cancelled'; started: boolean }
  | { kind: 'refused'; reason: string | undefined };

const cancelled = (started = false): LoadResult => ({ kind: 'cancelled', started });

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
    setup(setup: Setup, run: AbortSignal, job: JobHandle): Promise<Provisioned>;
  };
  /** The image that boots, and the one whose load failed (the header shows them in place of a status). */
  setBooting(booting: Booting | undefined): void;
  setFailed(failed: Booting | undefined): void;
  /** What the emulator reports: the status of a snapshot, the one a load starts from, and the pause it ends. */
  status(): RuntimeSnapshot['status'] | undefined;
  update(event: RuntimeUpdate): void;
  clearStatus(): void;
  unpause(): void;
  generation(): number;
  nextGeneration(): void;
  /** The package needs the system package source; the defaults need the ticked ids. */
  hasPackageSource: boolean;
  ticked(device: string): string[];
  /** The runtime can report its modules loaded (`modulesLoaded`, `loadStates`): the workspace is told what the runtime refused. Absent: it is not told. */
  modules?: {
    /** The modules of the boot and their load codes, answered when the runtime says its boot is through (a firmware event: a cold boot has one). */
    loaded(): Promise<ModuleState[]>;
    /** The load codes now, for a boot with no such event (a resume of a checkpoint). */
    states(): Promise<ModuleState[]>;
  };
  releaseHeldKeys(): void;
  setError(error: string): void;
  setReloadNote(note: string): void;
  resetHealth(): void;
  bumpCardRefresh(): void;
  refreshCardAfterQuietPeriod(): void;
}

export function createFirmwareLoad(deps: LoadDeps) {
  const { signal, source, buildInfo, provisioning } = deps;
  const { logInput } = deps.logWriter;
  const cancelControllerJob = () => void deps.runtime()?.cancelJob?.();

  /** The controller's `firmware.load` of one card. From the moment it is issued an abort of the run asks the controller to cancel its job. */
  async function controllerLoad(spec: LoadSpec, file: EmuSource | null, run: AbortSignal): Promise<LoadResult> {
    const r = deps.runtime();
    if (!r || !r.loadPath) return { kind: 'refused', reason: undefined };
    const stopped = () => signal.aborted || run.aborted;
    if (stopped()) return cancelled();
    const name = file?.name ?? spec.path;
    const starting = startBoot(name, file?.device ?? undefined);
    deps.releaseHeldKeys();
    deps.nextGeneration();
    deps.setError('');
    deps.clearStatus();
    buildInfo.unknown();
    // a boot or reset of the emulator: the indicator asks again
    if (deps.target.target().kind === 'emulator') deps.connection.noteConnection({ type: 'target' });
    deps.setReloadNote('');
    deps.setBooting(starting);
    logInput({ source: 'firmware', level: 'info', text: bootingScreen(starting) });
    deps.setFailed(undefined);
    deps.resetHealth();
    const began = performance.now();
    run.addEventListener('abort', cancelControllerJob, { once: true });
    try {
      // The controller applies these choices using the new image's device data.
      const snapshot = await r.loadPath(spec.path, {
        runtime: spec.runtime,
        dsp: spec.dsp,
        card: spec.card,
        sourceSha256: spec.sourceSha256,
        imageSha256: spec.imageSha256,
        resumePair: spec.resumePair,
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
      return stopped() ? cancelled(true) : { kind: 'running', resumed: false };
    } catch (e) {
      if (signal.aborted) return cancelled();
      if (isCancelled(e) || isCancelled((e as { cause?: unknown })?.cause)) {
        deps.setReloadNote(`Load of ${name} cancelled.`);
        logInput({ source: 'firmware', level: 'info', text: `loading ${name} cancelled` });
        if (deps.status()) await buildInfo.refresh();
        return cancelled();
      }
      const detail = message(e);
      deps.setError(detail);
      deps.setFailed(starting);
      deps.setReloadNote(loadFailure(name, detail));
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
    if (result.kind !== 'running') return result;
    return afterBoot(spec, why, run, rBeforeLoad);
  }

  /** The load codes of the boot, read when the runtime says its boot is through, or at once for a resume: told to the workspace unless another boot began or the run ended. */
  async function reportModules(workspace: LoadSpec['workspace'], resumed: boolean) {
    const generation = deps.generation();
    try {
      const states = await (resumed ? deps.modules!.states() : deps.modules!.loaded());
      if (!signal.aborted && generation === deps.generation()) workspace.modulesReported(states);
    } catch (e) {
      // an aborted or superseded boot has nothing to tell; anything else (no debug module, a failed read) is logged
      if (!signal.aborted && generation === deps.generation()) {
        logInput({
          source: 'firmware',
          level: 'warn',
          text: `the modules' load codes could not be read: ${message(e)}`,
        });
      }
    }
  }

  /**
   * What follows a boot that ended in a running emulator, whoever started it: the resume line and notice, the Provisioner (the package, the defaults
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
    deps.setReloadNote(`${why} ${new Date().toLocaleTimeString()}`);
    const { workspace } = spec;
    const outcome = resumeOutcome({
      on: !spec.cold,
      facts: workspace.resume(),
      loaded: buildInfo.info()?.runtime?.resume,
    });
    logInput({ source: 'firmware', level: 'info', text: resumeLine(outcome) });
    workspace.coldNotice(coldNotice(outcome, !!workspace.resume()?.resume));
    // the card named a checkpoint this load did not use: its record in the document is stale now
    if (outcome.kind === 'cold' && outcome.dropToken) await workspace.dropResume().catch(() => {});
    // what the Provisioner does after the boot: the package for a patched image this workbench booted, the defaults for a runtime of its own boot
    const device = deps.status()?.device;
    const active = buildInfo.info();
    if (device && active && hasFirmwareRuntime(active) && !stopped()) {
      const wantsPackage = !spec.imageSha256 && !!active.runtime?.patched && deps.hasPackageSource;
      // the defaults go on a card that was never set up, once: a set-up card keeps what it has
      const wantsDefaults = spec.runtime && workspace.needsSetUp && deps.ticked(device).length > 0;
      if (wantsPackage || wantsDefaults) {
        const done = await provisioning.setup(
          {
            device,
            imageId: active.runtime?.image_id,
            runtime,
            generation: deps.generation(),
            package: wantsPackage,
            defaults: wantsDefaults,
            setUpDone: wantsDefaults ? workspace.setUpDone : undefined,
          },
          run.signal,
          run.job,
        );
        if (done === 'cancelled') return cancelled(true);
        // a package that could not be written is a boot that did not load
        if (done === 'failed') return { kind: 'refused', reason: undefined };
      }
    }
    // a used card keeps the modules it has: the runtime's verdict on each goes to the workspace (a module built for another runtime stays refused)
    if (!workspace.needsSetUp && deps.modules && !stopped()) void reportModules(workspace, outcome.kind === 'resumed');
    return stopped() ? cancelled(true) : { kind: 'running', resumed: outcome.kind === 'resumed' };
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
