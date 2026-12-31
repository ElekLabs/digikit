// What the emulator runs and reports, for one Workbench owner and its native session: the status of the running image, its build info, the source
// file, the loads and the runtime's own commands. It holds no workspace: a workspace's card is loaded by the emulator target (`session/target`),
// which calls `load`; what the ticks and the app's start do with a workspace is `controls.ts`. Its parts are in `firmware/`: the defaults of a new
// workspace, the source file and its watcher, the build info, the load and the Provisioner.
import { createEffect, createMemo, createSignal, onCleanup } from 'solid-js';
import { registry, runtimeDeviceIds } from '@digi/workbench-core/data/device-profiles.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { JobBusyError, markReported, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import { isCancelled } from '@digi/workbench-core/modules/backend.ts';
import type { SystemPackage, activateSystemPackage } from '@digi/workbench-core/runtime/activate-system-package.ts';
import { reloadError, reloadLine } from '@digi/workbench-core/runtime/reload.ts';
import type { FirmwareInfo, RuntimeSnapshot, RuntimeUpdate } from '@digi/workbench-core/runtime/runtime.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import type { ConnectionApp } from '@digi/workbench-core/transfer/connection-state.ts';
import { EMULATOR_NO_RUNTIME, type TargetApp } from '@digi/workbench-core/transfer/target.ts';
import type { Booting } from '../startup/boot-core';
import { hasDspChoice } from '../dsp/dsp-core';
import { duration, failureEntry, reloadEntry, reloadFailureEntry } from '../log/log-core';
import type { LogWriter } from '../log/log';
import { createBuildInfo } from './firmware/build-info';
import { createFirmwareDefaults } from './firmware/defaults';
import { createFirmwareLoad } from './firmware/load';
import { createProvisioning, type ProvisioningDeps } from './firmware/provision';
import type { Notices } from '../notices/notices';
import type { StatusMessage } from '../shell/status-message';
import { createRunState } from './run-state';
import { createFirmwareSource } from './firmware/source';
import type { SessionRuntime } from './session';
import { errorText } from '@digi/error-text';

export type { LoadResult, LoadSpec } from './firmware/load';
export type { SetupResult } from './run-state';

type FirmwareRuntime = Pick<
  SessionRuntime,
  | 'loadPath'
  | 'firmwareInfo'
  | 'cancelJob'
  | 'controllerStatus'
  | 'join'
  | 'reloadModules'
  | 'restart'
  | 'pause'
  | 'resume'
>;

type FirmwareOptions = {
  emu: Pick<Host['emu'], 'pickSyx' | 'setSource' | 'sourceInfo'>;
  storage: KeyValue;
  runtime: () => FirmwareRuntime | undefined;
  stopSession?(): Promise<void>;
  signal: AbortSignal;
  jobs: Pick<JobsApp, 'runJob' | 'busy'>;
  target: Pick<TargetApp, 'target' | 'emulatorRuntime' | 'setEmulatorRuntime' | 'setEmulatorAvailable'>;
  connection: Pick<ConnectionApp, 'noteConnection'>;
  installer: Pick<ModuleInstaller, 'run'>;
  /** The ids of the default modules ticked for the device (the edition's list less the user's unticked ones). */
  ticked: (device: string) => string[];
  /** Replace the services the modules on the emulator's card need; resolves with the replaced files. */
  refreshServices: (device: string, signal?: AbortSignal) => Promise<string[]>;
  updateCardFiles: ProvisioningDeps['updateCardFiles'];
  systemPackage?: { read(): Promise<SystemPackage>; session(): Promise<Parameters<typeof activateSystemPackage>[0]> };
  logWriter: Pick<LogWriter, 'logEvent' | 'logInput'>;
  showSnapshot: (snapshot: RuntimeSnapshot) => void;
  releaseHeldKeys: () => void;
  setError: (error: string, cause?: unknown) => void;
  /** The status bar's message: progress and confirmations. */
  message: Pick<StatusMessage, 'progress' | 'confirm' | 'clear'>;
  /** What failed and must stay shown: the one place a failure is told to the user. */
  notices: Pick<Notices, 'post' | 'clear'>;
  watchSnapshotError: (error: string | null) => void;
  resetHealth: () => void;
  setBrowseDevice: (device: string) => void;
  clearInventory: () => void;
  bumpCardRefresh: () => void;
};

/** The key of the notice of a module reload that failed: one at a time. */
const RELOAD_FAILURE = 'module-reload';

/** Firmware commands and state for one Workbench owner and its native session. */
export function createEmulatorFirmware(options: FirmwareOptions) {
  const { runtime, signal, showSnapshot, setError, message, notices, bumpCardRefresh, clearInventory, resetHealth } =
    options;
  const { runJob, busy } = options.jobs;
  const { target, emulatorRuntime, setEmulatorRuntime, setEmulatorAvailable } = options.target;
  const { noteConnection } = options.connection;
  const { logInput, logEvent } = options.logWriter;
  const stopped = () => signal.aborted;

  /** What the emulator is doing, and what the running image reports: the one owner of both (`run-state.ts`). */
  const run = createRunState();
  const status = run.status;
  const [paused, setPaused] = createSignal(false);
  const [lastDevice, setLastDevice] = createSignal<string>();
  const [emulatorGeneration, setEmulatorGeneration] = createSignal(1);
  const nextGeneration = () => setEmulatorGeneration((n) => n + 1);
  const cancelControllerJob = () => void runtime()?.cancelJob?.();

  const defaults = createFirmwareDefaults(options.storage, stopped);
  const buildInfo = createBuildInfo({ read: () => runtime()?.firmwareInfo?.(), stopped, setEmulatorRuntime });
  const { info } = buildInfo;
  const [booting, setBooting] = createSignal<Booting>();
  const [failed, setFailed] = createSignal<Booting>();
  const source = createFirmwareSource({
    emu: options.emu,
    stopped,
    bootOwnsSource: () => busy('emulator') || !!booting(),
  });

  const cardTimers = new Set<ReturnType<typeof setTimeout>>();
  const refreshCardAfterQuietPeriod = () => {
    const timer = setTimeout(() => {
      cardTimers.delete(timer);
      if (!signal.aborted) bumpCardRefresh();
    }, 2500);
    cardTimers.add(timer);
  };
  onCleanup(() => cardTimers.forEach((timer) => clearTimeout(timer)));

  const update = (event: RuntimeUpdate) => {
    if (signal.aborted) return;
    if (event.type === 'error') {
      setError(event.error);
      return;
    }
    showSnapshot(event.snapshot);
    run.running(event.snapshot.status);
    const running = event.snapshot.status.device;
    // the module browser follows the emulator's device when it is one modules are built for
    if (target().kind === 'emulator' && lastDevice() !== running && registry.runtimeIds.includes(running))
      options.setBrowseDevice(running);
    setLastDevice(event.snapshot.status.device);
    setError(event.snapshot.status.error ?? '');
    options.watchSnapshotError(event.snapshot.status.error);
  };

  /**
   * An operation ended without a clean result: the run state is what the controller runs now, read from its report and never assumed. A controller
   * that runs an image is joined, which reports that image's status; one that runs nothing leaves the emulator stopped. A report that cannot be
   * read (or an image that cannot be joined) leaves the state as it was before, and the cause is logged: unknown is not stopped.
   */
  const reconcile = async () => {
    run.reconciling();
    const r = runtime();
    try {
      const report = await r?.controllerStatus?.();
      if (report?.firmware) await r?.join?.();
    } catch (error) {
      run.unreadable();
      logInput(failureEntry('emulator', 'reading the controller state', errorText(error)));
      return;
    }
    if (!run.loaded()) run.stopped();
  };

  const provisioning = createProvisioning({
    signal,
    runtime,
    generation: emulatorGeneration,
    jobs: options.jobs,
    installer: options.installer,
    refreshServices: options.refreshServices,
    updateCardFiles: options.updateCardFiles,
    systemPackage: options.systemPackage,
    controllerStatus: async () => (await runtime()?.controllerStatus?.()) ?? {},
    cancelControllerJob,
    logWriter: options.logWriter,
    message,
    bumpCardRefresh,
  });
  const loading = createFirmwareLoad({
    emu: options.emu,
    signal,
    runtime,
    target: options.target,
    connection: options.connection,
    logWriter: options.logWriter,
    source,
    buildInfo,
    provisioning,
    setBooting,
    setFailed,
    status,
    update,
    run,
    reconcile,
    unpause: () => setPaused(false),
    generation: emulatorGeneration,
    nextGeneration,
    hasPackageSource: !!options.systemPackage,
    ticked: options.ticked,
    releaseHeldKeys: options.releaseHeldKeys,
    setError,
    message,
    resetHealth,
    bumpCardRefresh,
    refreshCardAfterQuietPeriod,
  });

  // While an image boots, only its own device counts: an unknown image has none (no stale device, no faceplate).
  const knownDevice = createMemo(
    () => status()?.device ?? (booting() ? booting()!.device : (failed()?.device ?? lastDevice())),
  );
  /** A device without `[digikit]` has no runtime, no modules and no remote: it starts stock, and those pages say so. */
  const hasRuntime = (id: string | undefined) => id === undefined || runtimeDeviceIds.includes(id);
  const runtimeHere = () => hasRuntime(knownDevice());
  /** The device has a DSP or a second CPU with a stand-in: the "DSP" tick applies (unknown device: yes). */
  const dspHere = () => {
    const id = knownDevice();
    return id === undefined || !registry.ids.includes(id) || hasDspChoice(registry.get(id));
  };
  const emulatorLoaded = createMemo(run.loaded);
  createEffect(() => {
    setEmulatorAvailable(emulatorLoaded() && runtimeHere());
  });

  /** The guest installed a new image in the same controller session. */
  const refreshAfterFlash = (next: FirmwareInfo) => {
    if (signal.aborted) return;
    nextGeneration();
    resetHealth();
    if (target().kind === 'emulator') {
      clearInventory();
      noteConnection({ type: 'target' });
    }
    buildInfo.flashed(next);
    if (target().kind === 'emulator' && emulatorRuntime() === 'no')
      noteConnection({ type: 'noruntime', reason: EMULATOR_NO_RUNTIME });
    bumpCardRefresh();
    refreshCardAfterQuietPeriod();
  };

  /**
   * `dev.reload {build: true}`: the controller builds the stale ColdFire objects, applies the modules again from the objects on disk
   * and swaps module code into a restored main screen, or boots the new image; the result goes to the status area and the Log. A build
   * error is one short line in the status area; the Log has it with the compiler output as its detail. `follow`: the workspace follows its
   * build, so a new image becomes its build (the next checkpoint matches it). Runs inside the rebuild step's job.
   */
  const reloadModules = async (follow?: () => Promise<void>) => {
    const r = runtime();
    if (signal.aborted || !r?.reloadModules) return;
    setError('');
    notices.clear(RELOAD_FAILURE);
    message.progress('Reloading modules…');
    if (target().kind === 'emulator') clearInventory();
    try {
      const report = await r.reloadModules();
      if (signal.aborted) return;
      message.confirm(reloadLine(report));
      logInput(reloadEntry(report));
      resetHealth();
      setPaused(false);
      if (follow && (report.path === 'boot' || report.path === 'dsp')) await follow();
      await buildInfo.refresh();
    } catch (e) {
      if (signal.aborted) return;
      if (isCancelled(e)) {
        message.confirm('Module rebuild cancelled.');
        logInput({ source: 'firmware', level: 'info', text: 'module reload cancelled' });
        return;
      }
      const failure = reloadError(e);
      message.clear();
      // the Log line (with the compiler output as its detail) is written once, by the entry; the notice does not write it again
      logInput(reloadFailureEntry(failure));
      markReported(e);
      notices.post({ key: RELOAD_FAILURE, tone: 'error', text: failure.status }, e);
    } finally {
      if (!signal.aborted) bumpCardRefresh();
    }
  };

  const setEmulatorPaused = (pause: boolean) => {
    const r = runtime();
    if (signal.aborted || !r || busy('emulator')) return;
    if (pause) r.pause();
    else r.resume();
    setPaused(pause);
    logEvent('emulator', 'info', paused() ? 'paused' : 'resumed');
  };

  /** The controller's own reset of the running session: no file is read again, no card changes. */
  const restart = async () => {
    if (signal.aborted || busy('emulator')) return;
    const emulatorTarget = target().kind === 'emulator';
    try {
      await runJob('Resetting the emulator', { group: 'emulator' }, async () => {
        // The indicator asks again after reset.
        if (emulatorTarget) noteConnection({ type: 'target' });
        resetHealth();
        const began = performance.now();
        const s = await runtime()?.restart();
        if (signal.aborted) return;
        if (s) {
          nextGeneration();
          update({ type: 'snapshot', snapshot: s });
        }
        setPaused(false);
        await buildInfo.refresh();
        if (signal.aborted) return;
        if (target().kind === 'emulator' && emulatorRuntime() === 'no')
          noteConnection({ type: 'noruntime', reason: EMULATOR_NO_RUNTIME });
        logEvent('reset', 'info', `emulator reset · ${duration(performance.now() - began)}`);
        bumpCardRefresh();
        refreshCardAfterQuietPeriod();
      });
    } catch (e) {
      if (signal.aborted || e instanceof JobBusyError) return;
      // the Log line is the reset's own; the notice does not write the cause again
      logInput(failureEntry('reset', 'reset', errorText(e)));
      markReported(e);
      setError(errorText(e), e);
    }
  };

  /** Stop the emulator and forget what it reported: the work of a close, inside the caller's job. */
  const stop = async () => {
    options.releaseHeldKeys();
    run.stopping();
    try {
      await options.stopSession?.();
    } catch (error) {
      // a stop that failed may have left the emulator running: the controller's report says, and nothing is cleared that still belongs to it
      await reconcile();
      throw error;
    }
    run.stopped();
    buildInfo.clear();
    source.clear();
    nextGeneration();
    clearInventory();
  };

  return {
    load: loading.load,
    /** Do what a boot does after it, for one that an earlier page left running. */
    takeOver: loading.takeOver,
    /** Ask the controller to cancel the job it runs (a load, a rebuild). */
    cancel: cancelControllerJob,
    reloadModules,
    stop,
    /** Close the emulator as a job of its own, when it runs one. */
    async closeWorkspace() {
      if (!run.loaded()) return;
      await runJob('Closing emulator', { group: 'emulator' }, stop);
    },
    restart,
    status,
    emulatorLoaded,
    /** How the setup after the last boot ended (`run-state.ts`). */
    setup: run.setup,
    paused,
    source: source.source,
    booting,
    knownDevice,
    watching: source.watching,
    toggleWatching: source.toggleWatching,
    /** The source file as it is now: whether it changed since the last read. */
    pollSource: source.poll,
    /** The native picker, starting at the current file: the path chosen, or none. */
    pickFirmware: source.pick,
    defaultRuntime: defaults.runtime,
    defaultDsp: defaults.dsp,
    loadOnStart: defaults.loadOnStart,
    defaultRestore: defaults.restore,
    chooseDefaultRuntime: defaults.chooseRuntime,
    chooseDefaultDsp: defaults.chooseDsp,
    chooseDefaultRestore: defaults.chooseRestore,
    chooseLoadOnStart: defaults.chooseLoadOnStart,
    useDsp: defaults.useDsp,
    info,
    startupPrepatched: buildInfo.startupPrepatched,
    refreshInfo: buildInfo.refresh,
    emulatorGeneration,
    runtimeHere,
    dspHere,
    update,
    refreshAfterFlash,
    pause: () => setEmulatorPaused(true),
    resume: () => setEmulatorPaused(false),
  };
}

export type EmulatorFirmware = ReturnType<typeof createEmulatorFirmware>;
