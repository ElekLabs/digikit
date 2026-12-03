import { createEffect, createMemo, createSignal, onCleanup, untrack } from 'solid-js';
import { registry, runtimeDeviceIds } from '@digi/workbench-core/data/device-profiles.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import { provision, type ProvisionTarget } from '@digi/workbench-core/firmware/provisioner.ts';
import { hasFirmwareRuntime } from '@digi/workbench-core/firmware/firmware-image.ts';
import type { EmuLaunch, EmuSource, Host } from '@digi/workbench-core/host/host.ts';
import type { WorkspaceResumePair } from '@digi/workbench-core/host/workspace.ts';
import { JobBusyError, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import { isCancelled } from '@digi/workbench-core/modules/backend.ts';
import { activateSystemPackage, type SystemPackage } from '@digi/workbench-core/runtime/activate-system-package.ts';
import { reloadError, reloadLine } from '@digi/workbench-core/runtime/reload.ts';
import type { FirmwareInfo, RuntimeSnapshot, RuntimeUpdate } from '@digi/workbench-core/runtime/runtime.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import type { ConnectionApp } from '@digi/workbench-core/transfer/connection-state.ts';
import { EMULATOR_NO_RUNTIME, type TargetApp } from '@digi/workbench-core/transfer/target.ts';
import { booting as startBoot, bootingScreen, loadFailure, type Booting } from '../boot-core';
import { dspPending, hasDspChoice, readDspChoice, startupDsp, writeDspChoice } from '../dsp-core';
import { contractLine, duration, failureEntry, firmwareEntry, reloadEntry, reloadFailureEntry } from '../log-core';
import type { LogWriter } from '../log';
import type { EmuLaunch as Launch } from '@digi/workbench-core/host/host.ts';
import type { ModuleState } from '@digi/dk-session';
import { createPrefs } from '../prefs';
import { coldNotice, resumeOutcome, resumeLine, type ResumeFacts } from './resume';
import type { SessionRuntime } from './session';

const RUNTIME_KEY = 'digikit.bootRuntime';
const LOAD_ON_START_KEY = 'digikit.loadOnStart';
const RESUME_KEY = 'digikit.resumeCheckpoint';

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

export interface WorkspaceBoot {
  path: string;
  card: string;
  runtime: boolean;
  dsp: boolean;
  sourceSha256: string;
  imageSha256?: string;
  /** The workspace's saved running state as plain files (the mount expanded it), offered to the load when the document restores it. */
  resumePair?: WorkspaceResumePair;
  /** The card has no checkpoint: the defaults are installed once, then the card is checkpointed. */
  fresh?: boolean;
  preserve(): Promise<void>;
  /**
   * Present for the unsaved workspace: it follows its firmware file (the file watch and the module reload work, keeping the card). Called when
   * the file or the build changed: the document takes the file as it is now, and the new source hash comes back. Absent: the build is pinned.
   */
  follow?(): Promise<{ sourceSha256: string }>;
  /** Write the workspace's checkpoint (after the defaults went on a fresh card). */
  checkpoint?(): Promise<void>;
  /** The card's checkpoint was not used: forget the saved running state (the controller dropped its name from the card). */
  dropResume?(): Promise<void>;
  /** What the workspace's document says about its saved running state, as it is now (read at each open, for the Log line). */
  resume?(): ResumeFacts | undefined;
  /** A line for the notice strip when a workspace that saved its running state started cold (and why); none clears it. */
  coldNotice?(text: string | undefined): void;
}

/** What the open workspace does for for the firmware: the app's start, a new firmware, the runtime tick. */
export interface WorkspaceDriver {
  startup(launch: Pick<Launch, 'syx' | 'card' | 'runtime'>, loadOnStart: boolean): Promise<void>;
  newFromFirmware(input: { path: string }): Promise<boolean>;
  setRuntime(on: boolean): Promise<void>;
  setDsp(on: boolean): Promise<void>;
  /** The open workspace's choice to restore its checkpoint on open (its document has it); none while no workspace with an emulator is open. */
  restoreCheckpoint(): boolean | undefined;
  setRestoreCheckpoint(on: boolean): Promise<void>;
}

type FirmwareRuntime = Pick<
  SessionRuntime,
  'loadPath' | 'firmwareInfo' | 'cancelJob' | 'controllerStatus' | 'reloadModules' | 'restart' | 'pause' | 'resume'
>;

type Setup = {
  device: string;
  imageId: unknown;
  rBeforeLoad: ReturnType<FirmwareOptions['runtime']>;
  generation: number;
  package: boolean;
  defaults: boolean;
  /** After the defaults were installed: keep the card (a workspace's checkpoint). */
  checkpoint?: () => Promise<void>;
};

type FirmwareOptions = {
  emu: Pick<Host['emu'], 'pickSyx' | 'setSource' | 'sourceInfo'>;
  storage: KeyValue;
  runtime: () => FirmwareRuntime | undefined;
  stopSession?(): Promise<void>;
  /** The workspace of the app, when there is one (late: it is made after the firmware). */
  workspaces?: () => WorkspaceDriver | undefined;
  /** Resolves with the modules of the boot and their load codes once the runtime reports its module load done (a firmware event). */
  modulesLoaded?: () => Promise<ModuleState[]>;
  signal: AbortSignal;
  jobs: Pick<JobsApp, 'runJob' | 'busy'>;
  target: Pick<TargetApp, 'target' | 'emulatorRuntime' | 'setEmulatorRuntime' | 'setEmulatorAvailable'>;
  connection: Pick<ConnectionApp, 'noteConnection'>;
  installer: Pick<ModuleInstaller, 'run'>;
  /** Replace the services the modules on the emulator's card need; resolves with the replaced files. */
  /** The ids of the default modules ticked for the device (the edition's list less the user's unticked ones). */
  ticked: (device: string) => string[];
  refreshServices: (device: string, signal?: AbortSignal) => Promise<string[]>;
  systemPackage?: { read(): Promise<SystemPackage>; session(): Promise<Parameters<typeof activateSystemPackage>[0]> };
  logWriter: Pick<LogWriter, 'logEvent' | 'logInput'>;
  showSnapshot: (snapshot: RuntimeSnapshot) => void;
  releaseHeldKeys: () => void;
  setError: (error: string) => void;
  setReloadNote: (note: string) => void;
  watchSnapshotError: (error: string | null) => void;
  resetHealth: () => void;
  controllerBusy: () => boolean;
  setBrowseDevice: (device: string) => void;
  clearInventory: () => void;
  bumpCardRefresh: () => void;
};

/** Firmware commands and state for one Workbench owner and its native session. */
export function createEmulatorFirmware(options: FirmwareOptions) {
  const {
    emu,
    storage,
    runtime,
    signal,
    installer,
    ticked,
    refreshServices,
    systemPackage: packageSource,
    showSnapshot,
    releaseHeldKeys,
    setError,
    setReloadNote,
    watchSnapshotError,
    resetHealth,
    controllerBusy,
    setBrowseDevice,
    clearInventory,
    bumpCardRefresh,
  } = options;
  const { modulesLoaded } = options;
  const { runJob, busy } = options.jobs;
  const { target, emulatorRuntime, setEmulatorRuntime, setEmulatorAvailable } = options.target;
  const { noteConnection } = options.connection;
  const { logInput, logEvent } = options.logWriter;
  const { readPref, writePref } = createPrefs(storage);
  const [workspaceBoot, setWorkspaceBoot] = createSignal<WorkspaceBoot>();

  const [status, setStatus] = createSignal<RuntimeSnapshot['status']>();
  const [paused, setPaused] = createSignal(false);
  const [source, setSource] = createSignal<EmuSource>();
  const [booting, setBooting] = createSignal<Booting>();
  const [lastDevice, setLastDevice] = createSignal<string>();
  const [failed, setFailed] = createSignal<Booting>();
  const [watching, setWatching] = createSignal(true);
  // the runtime and DSP choices are the defaults of a new workspace; an open workspace's document holds its own
  const [defaultRuntime, setDefaultRuntime] = createSignal(readPref(RUNTIME_KEY) !== 'off');
  const [defaultDsp, setDefaultDsp] = createSignal(readDspChoice(storage));
  const bootRuntime = () => workspaceBoot()?.runtime ?? defaultRuntime();
  const bootDsp = () => workspaceBoot()?.dsp ?? defaultDsp();
  /** The workspace follows its firmware file (the unsaved one); a saved workspace pins its build. */
  const followsSource = () => !!workspaceBoot()?.follow;
  const [loadOnStart, setLoadOnStart] = createSignal(readPref(LOAD_ON_START_KEY) === 'on');
  // the default of a new workspace (on by default); an open workspace's document holds its own: it opens by restoring its checkpoint when it
  // has one, and off it always boots
  const [defaultRestore, setDefaultRestore] = createSignal(readPref(RESUME_KEY) !== 'off');
  const resumeOn = () => options.workspaces?.()?.restoreCheckpoint() ?? defaultRestore();
  /** The next open of the workspace boots, once (the Cold boot action). */
  let coldOnce = false;
  const [info, setInfo] = createSignal<FirmwareInfo>();
  const [startupPrepatched, setStartupPrepatched] = createSignal<boolean>();
  const [emulatorGeneration, setEmulatorGeneration] = createSignal(1);
  let lastModified: number | undefined;
  let verifiedFlash: { imageSha256: string; recipe: string } | undefined;

  const cancelControllerJob = () => void runtime()?.cancelJob?.();

  const chooseRuntime = (on: boolean) => {
    if (signal.aborted) return;
    // with a workspace open the choice is the workspace's (its document); without one it is the default of the next
    const driver = options.workspaces?.();
    if (workspaceBoot() && driver) {
      void driver.setRuntime(on).catch((e) => setError(message(e)));
      return;
    }
    setDefaultRuntime(on);
    writePref(RUNTIME_KEY, on ? 'on' : 'off');
  };
  const chooseDsp = (on: boolean) => {
    if (signal.aborted) return;
    // with a workspace open the choice is the workspace's (its document); without one it is the default of the next
    const driver = options.workspaces?.();
    if (workspaceBoot() && driver) {
      void driver.setDsp(on).catch((e) => setError(message(e)));
      return;
    }
    setDefaultDsp(on);
    writeDspChoice(storage, on);
  };
  const chooseLoadOnStart = (on: boolean) => {
    if (signal.aborted) return;
    setLoadOnStart(on);
    writePref(LOAD_ON_START_KEY, on ? 'on' : 'off');
  };
  const chooseDefaultRestore = (on: boolean) => {
    if (signal.aborted) return;
    setDefaultRestore(on);
    writePref(RESUME_KEY, on ? 'on' : 'off');
  };
  const chooseResume = (on: boolean) => {
    if (signal.aborted) return;
    // with a workspace open the choice is the workspace's (its document); without one it is the default of the next
    const driver = options.workspaces?.();
    if (driver?.restoreCheckpoint() !== undefined) {
      void driver.setRestoreCheckpoint(on).catch((e) => setError(message(e)));
      return;
    }
    chooseDefaultRestore(on);
  };
  const toggleWatching = () => {
    if (!signal.aborted) setWatching((on) => !on);
  };

  const cardTimers = new Set<ReturnType<typeof setTimeout>>();
  const refreshCardAfterQuietPeriod = () => {
    const timer = setTimeout(() => {
      cardTimers.delete(timer);
      if (!signal.aborted) bumpCardRefresh();
    }, 2500);
    cardTimers.add(timer);
  };
  onCleanup(() => cardTimers.forEach((timer) => clearTimeout(timer)));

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
  /** The tick differs from the running image: it applies at the next Reload or Open. */
  const dspIsPending = () => dspHere() && dspPending(bootDsp(), info()?.dsp);

  const emulatorLoaded = createMemo(() => !!status());
  createEffect(() => {
    setEmulatorAvailable(emulatorLoaded() && runtimeHere());
  });

  const update = (event: RuntimeUpdate) => {
    if (signal.aborted) return;
    if (event.type === 'error') {
      setError(event.error);
      return;
    }
    showSnapshot(event.snapshot);
    setStatus(event.snapshot.status);
    const running = event.snapshot.status.device;
    // the module browser follows the emulator's device when it is one modules are built for
    if (target().kind === 'emulator' && lastDevice() !== running && registry.runtimeIds.includes(running))
      setBrowseDevice(running);
    setLastDevice(event.snapshot.status.device);
    setError(event.snapshot.status.error ?? '');
    watchSnapshotError(event.snapshot.status.error);
  };

  // Stock and prepatched control images may not contain the runtime. While booting, presence is unknown.
  createEffect(() => {
    const i = info();
    setEmulatorRuntime(i === undefined ? 'unknown' : hasFirmwareRuntime(i) ? 'yes' : 'no');
  });
  /** Reload always uses the startup file, not the firmware installed by a guest flash. */
  const runtimePending = () => {
    const i = info();
    return (
      !!i &&
      runtimeHere() &&
      !workspaceBoot() &&
      startupPrepatched() === false &&
      bootRuntime() !== hasFirmwareRuntime(i)
    );
  };
  /** What the running image got from the runtime patch, for the header. */
  const refreshInfo = async (startup = false) => {
    if (signal.aborted) return;
    try {
      const next = await runtime()?.firmwareInfo?.();
      if (!signal.aborted) {
        if (startup) setStartupPrepatched(next && next.runtime?.patched === false);
        setInfo(
          next?.imageSha256 && next.imageSha256 === verifiedFlash?.imageSha256
            ? { ...next, flashedRecipe: verifiedFlash.recipe }
            : next,
        );
      }
    } catch {
      if (!signal.aborted) {
        if (startup) setStartupPrepatched(undefined);
        setInfo(undefined);
      }
    }
  };
  /** The guest installed a new image in the same controller session. */
  const refreshAfterFlash = (next: FirmwareInfo) => {
    if (signal.aborted) return;
    setEmulatorGeneration((n) => n + 1);
    resetHealth();
    if (target().kind === 'emulator') {
      clearInventory();
      noteConnection({ type: 'target' });
    }
    verifiedFlash =
      next.imageSha256 && next.flashedRecipe
        ? { imageSha256: next.imageSha256, recipe: next.flashedRecipe }
        : undefined;
    setInfo(next);
    setEmulatorRuntime(hasFirmwareRuntime(next) ? 'yes' : 'no');
    if (target().kind === 'emulator' && !hasFirmwareRuntime(next))
      noteConnection({ type: 'noruntime', reason: EMULATOR_NO_RUNTIME });
    bumpCardRefresh();
    refreshCardAfterQuietPeriod();
  };
  /** The reason the last `firmware.load` failed, for the workspace's notice. */
  let lastLoadError: string | undefined;
  /** Start a new firmware session through the controller's `firmware.load`. */
  const boot = async (
    path: string,
    file: EmuSource | null,
    choices: {
      runtime: boolean;
      card?: string;
      dsp?: boolean;
      sourceSha256?: string;
      imageSha256?: string;
      start?: 'cold';
      resumePair?: WorkspaceResumePair;
    },
  ) => {
    const r = runtime();
    if (!r || signal.aborted) return;
    lastLoadError = undefined;
    const name = file?.name ?? path;
    const starting = startBoot(name, file?.device ?? undefined);
    releaseHeldKeys();
    setEmulatorGeneration((n) => n + 1);
    setError('');
    setStatus(undefined);
    setInfo(undefined);
    // a boot or reset of the emulator: the indicator asks again
    if (target().kind === 'emulator') noteConnection({ type: 'target' });
    setReloadNote('');
    setBooting(starting);
    logInput({ source: 'firmware', level: 'info', text: bootingScreen(starting) });
    setFailed(undefined);
    resetHealth();
    const began = performance.now();
    try {
      if (!r.loadPath) throw new Error('no reload');
      // The controller applies these choices using the new image's device data.
      const snapshot = await r.loadPath(path, { ...choices, dsp: choices.dsp ?? bootDsp() });
      if (signal.aborted) return false;
      update({ type: 'snapshot', snapshot });
      setPaused(false);
      verifiedFlash = undefined; // Open/Reload replaces the running image from the selected startup file.
      await refreshInfo(true);
      if (signal.aborted) return false;
      if (target().kind === 'emulator' && emulatorRuntime() === 'no')
        noteConnection({ type: 'noruntime', reason: EMULATOR_NO_RUNTIME });
      const s = status();
      if (s)
        logInput(
          firmwareEntry({
            name,
            device: s.device,
            version: s.version,
            patch: info()?.runtime,
            ms: performance.now() - began,
          }),
        );
      // another firmware may be another device: its card folder and its memory (the runtime needs a moment to load its modules)
      bumpCardRefresh();
      refreshCardAfterQuietPeriod();
      return true;
    } catch (e) {
      if (signal.aborted) return false;
      if (isCancelled(e) || isCancelled((e as { cause?: unknown })?.cause)) {
        setReloadNote(`Load of ${name} cancelled.`);
        logInput({ source: 'firmware', level: 'info', text: `loading ${name} cancelled` });
        if (status()) await refreshInfo();
        return false;
      }
      const detail = message(e);
      lastLoadError = detail;
      setError(detail);
      setFailed(starting);
      setReloadNote(loadFailure(name, detail));
      logInput(failureEntry('firmware', `loading ${name}`, detail));
      if (status()) await refreshInfo(); // A refused load can restore the previous live session.
      return false;
    } finally {
      if (!signal.aborted) setBooting(undefined);
    }
  };
  /** Make `path` the console's firmware file and boot it; the controller reads it from its path. */
  /**
   * The Provisioner after a boot of this workbench: the system package for a patched image, the services on the card, the ticked defaults (a
   * pinned workspace skips the defaults, an image with a flash hash skips the package). One job of the emulator group; the package is its own job of the target group.
   */
  const provisionAfterBoot = (setup: Setup): { packageOk: Promise<boolean>; finished: Promise<void> } => {
    // `packageOk` settles as soon as the package step is over (true when there is none), so a plain boot reports its result without waiting for the defaults
    let settlePackage!: (ok: boolean) => void;
    const packageOk = new Promise<boolean>((resolve) => (settlePackage = resolve));
    if (!setup.package) settlePackage(true);
    const finished = provisionRun(setup, settlePackage).finally(() => settlePackage(true));
    return { packageOk, finished };
  };
  const provisionRun = async (setup: Setup, settlePackage: (ok: boolean) => void): Promise<void> => {
    let packageDone = !setup.package;
    let installed = false;
    const stop = new AbortController();
    const stopSignal = AbortSignal.any([signal, stop.signal]);
    const cancel = () => {
      stop.abort();
      cancelControllerJob();
    };
    const check = () => {
      if (setup.generation !== emulatorGeneration() || setup.rBeforeLoad !== runtime())
        throw new Error('The emulator firmware changed.');
    };
    const log: ProvisionTarget['log'] = (entry) => logInput({ source: 'firmware', ...entry });
    try {
      await runJob('Setting up the runtime', { group: 'emulator', cancel }, async (job) => {
        const result = await provision(
          {
            check,
            signal: stopSignal,
            progress: job.progress,
            controllerStatus: async () => (await runtime()?.controllerStatus?.()) ?? {},
            session: () => packageSource!.session(),
            refreshServices: () => refreshServices(setup.device, stopSignal),
            log,
            packageStep: (run) =>
              runJob('Installing system package', { group: 'target', cancel }, (j) => run(j.progress)),
          },
          installer,
          {
            device: setup.device,
            where: 'emulator',
            systemPackage: setup.package
              ? {
                  async read() {
                    const pkg = await packageSource!.read();
                    // the package is written only to the image the controller reported: without its id the target cannot be told from another firmware
                    if (typeof setup.imageId !== 'string') throw new Error('The booted firmware reported no image id.');
                    return pkg;
                  },
                  identity: { device: setup.device, imageId: setup.imageId as string },
                  done: (changed) => {
                    packageDone = true;
                    settlePackage(true);
                    log({
                      level: 'info',
                      text: changed ? 'System package verified and active.' : 'System package already active.',
                    });
                  },
                }
              : undefined,
            defaults: setup.defaults,
            services: 'if-needed',
            install: { signal: stopSignal, stillBooting: controllerBusy, page: false },
          },
        );
        if (signal.aborted) return;
        const { defaults } = result;
        if (defaults.kind === 'done') {
          setReloadNote(`Default modules ready. ${defaults.ids.join(', ')}`);
          installed = true;
        } else if (defaults.kind === 'failed')
          setReloadNote(`${defaults.moduleId ? `default module ${defaults.moduleId}` : 'default modules'} failed`);
      });
      if (installed && setup.checkpoint) {
        try {
          await setup.checkpoint();
        } catch (e) {
          if (!signal.aborted) logInput(failureEntry('firmware', 'checkpoint after the default modules', message(e)));
        }
      }
    } catch (e) {
      if (signal.aborted) return;
      if (e instanceof JobBusyError && !setup.package) return;
      if (!packageDone) settlePackage(false);
      const problem = stopSignal.aborted
        ? 'Setup was stopped. The package may already be on the card.'
        : e instanceof JobBusyError
          ? 'The target is busy.'
          : message(e);
      if (!packageDone) {
        const detail = `${problem} If the target is still core-only, choose Transfer → Modules → Install system package. Otherwise reload the firmware again.`;
        setReloadNote(`System package install failed. ${detail}`);
        logInput(failureEntry('firmware', 'system package setup', detail));
      } else {
        setReloadNote(`Default modules failed. ${problem}`);
        logInput(failureEntry('firmware', 'default modules', problem));
      }
    } finally {
      // The private card is already mounted. Keep it tracked so the user can save, close, or install the package manually.
      if (!signal.aborted) bumpCardRefresh();
    }
  };
  /** One Log line for a module the runtime refused for its runtime, read when the runtime reports its modules loaded (not at a set time). */
  const contractCheck = async (generation: number) => {
    try {
      const states = await modulesLoaded!();
      if (signal.aborted || generation !== emulatorGeneration()) return;
      const line = contractLine(states);
      if (line) logInput({ source: 'firmware', level: 'info', text: line });
    } catch {
      /* the boot ended, or the runtime has no debug module to report on: no line */
    }
  };
  const bootPath = async (
    path: string,
    why: string,
    options: { runtime?: boolean; card?: string; workspace?: WorkspaceBoot } = {},
  ) => {
    if (signal.aborted) return;
    if (workspaceBoot() && !options.workspace) {
      setError('Close the workspace to open other firmware.');
      return;
    }
    const pinned = options.workspace;
    const wasFresh = !!pinned?.fresh;
    const withRuntime = options.workspace?.runtime ?? options.runtime ?? bootRuntime();
    const base = path.split(/[\\/]/).pop() || path;
    let setup: Setup | undefined;
    try {
      const loaded = await runJob(`Loading ${base}`, { group: 'emulator', cancel: cancelControllerJob }, async () => {
        if (signal.aborted) return false;
        const file = await emu.setSource(path);
        if (signal.aborted) return false;
        setSource(file ?? undefined);
        lastModified = file?.modified_ms;
        const rBeforeLoad = runtime();
        // a workspace restores its checkpoint when the load finds one; off (the pref, or the Cold boot action once) it boots
        const resuming = resumeOn() && !coldOnce;
        coldOnce = false;
        const ok = await untrack(() =>
          boot(
            path,
            file,
            options.workspace
              ? { ...options.workspace, ...(resuming ? {} : { start: 'cold' as const }) }
              : { runtime: withRuntime, card: options.card },
          ),
        );
        if (ok && !signal.aborted) {
          setReloadNote(`${why} ${new Date().toLocaleTimeString()}`);
          if (options.workspace) {
            const outcome = resumeOutcome({
              on: resuming,
              facts: options.workspace.resume?.(),
              loaded: info()?.runtime?.resume,
            });
            logInput({ source: 'firmware', level: 'info', text: resumeLine(outcome) });
            options.workspace.coldNotice?.(coldNotice(outcome, !!options.workspace.resume?.()?.resume));
            // the card named a checkpoint this load did not use: its record in the document is stale now
            if (outcome.kind === 'cold' && outcome.dropToken) await options.workspace.dropResume?.().catch(() => {});
          }
        }
        // what the Provisioner does after the boot: the package for a patched image this workbench booted, the defaults for a runtime of its own boot
        const device = status()?.device;
        const active = info();
        if (ok && device && active && hasFirmwareRuntime(active) && !signal.aborted) {
          const wantsPackage = !options.workspace?.imageSha256 && !!active.runtime?.patched && !!packageSource;
          // the defaults go on a fresh card of a workspace only: a used card keeps what it has
          const wantsDefaults = withRuntime && !!options.workspace?.fresh && ticked(device).length > 0;
          if (wantsPackage || wantsDefaults)
            setup = {
              device,
              imageId: active.runtime?.image_id,
              rBeforeLoad,
              generation: emulatorGeneration(),
              package: wantsPackage,
              defaults: wantsDefaults,
              checkpoint:
                wantsDefaults && pinned?.checkpoint
                  ? async () => {
                      await pinned.checkpoint!();
                      pinned.fresh = false; // the card is used now: a reload installs nothing
                    }
                  : undefined,
            };
        }
        return ok;
      });
      // the setup is its own job in the same group: it starts after the load job ended. A pinned workspace waits for it; a plain boot does not.
      if (loaded && setup && !signal.aborted) {
        const run = provisionAfterBoot(setup);
        if (options.workspace) await run.finished;
        else {
          // a plain boot reports a failed system package as not loaded (the last-firmware pref is kept); the services and defaults go on in the background
          void run.finished;
          if (!(await run.packageOk)) return false;
        }
      }
      // a used card keeps the modules it has: one built for another runtime stays refused, so say how to fix it
      if (loaded && !wasFresh && options.workspace && modulesLoaded && !signal.aborted)
        void contractCheck(emulatorGeneration());
      return loaded;
    } catch (e) {
      if (signal.aborted || e instanceof JobBusyError) return;
      setError(message(e));
    }
  };
  /** The unsaved workspace takes its firmware file as it is now (its hash, no image pin); a pinned one is left as it is. */
  const refollow = async () => {
    const follow = workspaceBoot()?.follow;
    if (!follow) return;
    const { sourceSha256 } = await follow();
    setWorkspaceBoot((current) => (current ? { ...current, sourceSha256, imageSha256: undefined } : current));
  };
  /** Boot the console's firmware file again; `changed`: the file or the build is new, so a workspace that follows it takes it first. */
  const reload = async (why: string, changed = false) => {
    if (workspaceBoot()) {
      try {
        await workspaceBoot()!.preserve();
        if (changed) await refollow();
        await bootPath(workspaceBoot()!.path, why, { workspace: workspaceBoot()! });
      } catch (e) {
        setError(message(e));
      }
      return;
    }
    const path = source()?.path;
    if (path) await bootPath(path, why);
  };
  /** The native picker; the picked file becomes the console's file and boots. */
  const openFirmware = async () => {
    if (signal.aborted) return;
    const driver = options.workspaces?.();
    try {
      const path = await emu.pickSyx(workspaceBoot()?.path ?? source()?.path ?? null);
      // a firmware from Choose file is a new unsaved workspace
      if (path) {
        if (driver) await driver.newFromFirmware({ path });
        else if (!workspaceBoot()) await bootPath(path, 'Opened at');
      }
    } catch (error) {
      if (!signal.aborted) throw error;
    }
  };
  /** `dev.reload {build: true}`: the controller builds the stale ColdFire objects, applies the modules again from the objects on disk
   * and swaps module code into a restored main screen, or boots the new image; the result goes to the status area and the Log. A build
   * error is one short line in the status area; the Log has it with the compiler output as its detail. */
  const reloadModules = async () => {
    if (workspaceBoot() && !followsSource()) {
      setError('This workspace uses a fixed firmware build. Close it to rebuild modules.');
      return;
    }
    const r = runtime();
    if (signal.aborted || !r?.reloadModules) return;
    try {
      await runJob('Reloading modules', { group: 'emulator' }, async () => {
        setError('');
        setReloadNote('Reloading modules…');
        if (target().kind === 'emulator') clearInventory();
        try {
          const report = await r.reloadModules!();
          if (signal.aborted) return;
          setReloadNote(reloadLine(report));
          logInput(reloadEntry(report));
          resetHealth();
          setPaused(false);
          // a new image came: the workspace that follows its build takes it (the next checkpoint matches it)
          if (report.path === 'boot' || report.path === 'dsp') await refollow();
          await refreshInfo();
        } catch (e) {
          if (signal.aborted) return;
          if (isCancelled(e)) {
            setReloadNote('Module rebuild cancelled.');
            logInput({ source: 'firmware', level: 'info', text: 'module reload cancelled' });
            return;
          }
          const failure = reloadError(e);
          setReloadNote(failure.status);
          logInput(reloadFailureEntry(failure));
        } finally {
          if (!signal.aborted) bumpCardRefresh();
        }
      });
    } catch (e) {
      if (!signal.aborted && !(e instanceof JobBusyError)) setError(message(e));
    }
  };
  /** Apply the runtime choice and reload from the action offered on other pages. */
  const reloadWithRuntime = () => {
    chooseRuntime(true);
    if (workspaceBoot() && options.workspaces?.()) return; // the workspace restarts on its new runtime
    void reload('Reloaded with the runtime at');
  };
  /** A boot owns the source file and its timestamp from its first step to its end: the watcher reads and reloads nothing meanwhile. */
  const bootOwnsSource = () => busy('emulator') || !!booting();
  const pollSource = async () => {
    if (signal.aborted || (workspaceBoot() && !followsSource()) || bootOwnsSource()) return;
    try {
      const file = await emu.sourceInfo();
      // a boot that started while the read was out has set the source and the timestamp itself
      if (signal.aborted || bootOwnsSource()) return;
      setSource(file ?? undefined);
      if (!file) return;
      const changed = lastModified !== undefined && file.modified_ms !== lastModified;
      lastModified = file.modified_ms;
      // with a workspace driver every boot is a workspace's (Choose file, the start): a file that changed with none open is no boot's
      // to repeat, and a plain boot here would run beside the workspace's, with no card and no defaults
      const orphan = !!options.workspaces?.() && !workspaceBoot();
      if (changed && watching() && !orphan) await reload('Reloaded after a change at', true);
    } catch {
      /* the file may be mid-write; the next poll sees it */
    }
  };

  const applyLaunch = async (launch: EmuLaunch) => {
    if (launch.loaded) await pollSource();
    // The launcher's `--no-dsp` / `--dsp-on` wins over the saved choice for this session, also for the first load below; only a
    // click on the tick saves a choice. The controller reports the flag before any firmware is loaded.
    await refreshInfo(launch.loaded);
    if (signal.aborted) return;
    const dsp = startupDsp(bootDsp(), info()?.dsp);
    if (dsp !== bootDsp()) setDefaultDsp(dsp);
    if (launch.loaded) {
      if (dspIsPending()) await reload(`Started with DSP ${dsp ? 'on' : 'off'} at`);
      return;
    }
    // What starts is `startupPlan`: a command-line file is a new unsaved workspace, "Auto-load firmware" reopens the last workspace.
    const driver = options.workspaces?.();
    if (driver) await driver.startup(launch, loadOnStart());
    else if (launch.syx)
      await bootPath(launch.syx, 'Loaded at', { runtime: launch.runtime ?? undefined, card: launch.card ?? undefined });
  };

  const setEmulatorPaused = (pause: boolean) => {
    const r = runtime();
    if (signal.aborted || !r || busy('emulator')) return;
    if (pause) r.pause();
    else r.resume();
    setPaused(pause);
    logEvent('emulator', 'info', paused() ? 'paused' : 'resumed');
  };
  const reset = async () => {
    if (signal.aborted || busy('emulator')) return;
    if (workspaceBoot()) {
      await reload('Reset at').catch((e) => setError(message(e)));
      return;
    }
    try {
      await runJob('Resetting the emulator', { group: 'emulator' }, () =>
        untrack(async () => {
          // The indicator asks again after reset.
          if (target().kind === 'emulator') noteConnection({ type: 'target' });
          resetHealth();
          const began = performance.now();
          const s = await runtime()?.restart();
          if (signal.aborted) return;
          if (s) {
            setEmulatorGeneration((n) => n + 1);
            update({ type: 'snapshot', snapshot: s });
          }
          setPaused(false);
          await refreshInfo();
          if (signal.aborted) return;
          if (target().kind === 'emulator' && emulatorRuntime() === 'no')
            noteConnection({ type: 'noruntime', reason: EMULATOR_NO_RUNTIME });
          logEvent('reset', 'info', `emulator reset · ${duration(performance.now() - began)}`);
          bumpCardRefresh();
          refreshCardAfterQuietPeriod();
        }),
      );
    } catch (e) {
      if (signal.aborted || e instanceof JobBusyError) return;
      setError(message(e));
      logInput(failureEntry('reset', 'reset', message(e)));
    }
  };

  return {
    async bootWorkspace(pinned: WorkspaceBoot) {
      const ok = await bootPath(pinned.path, 'Workspace started at', { workspace: pinned });
      if (ok) setWorkspaceBoot(pinned);
      return !!ok;
    },
    /** The open workspace's runtime choice changed (its document has it): start it again on that choice, keeping its card. */
    async setWorkspaceRuntime(runtime: boolean) {
      setWorkspaceBoot((current) => (current ? { ...current, runtime, imageSha256: undefined } : current));
      await reload('Runtime changed at');
    },
    /** The open workspace's DSP choice changed (its document has it): start it again on that choice, keeping its card. */
    async setWorkspaceDsp(dsp: boolean) {
      setWorkspaceBoot((current) => (current ? { ...current, dsp, imageSha256: undefined } : current));
      await reload('DSP changed at');
    },
    /** The workspace follows its firmware file (`follow`), or pins its build (none): Save As of the unsaved workspace makes it a pinned one. */
    setWorkspaceFollow(follow: WorkspaceBoot['follow']) {
      setWorkspaceBoot((current) => (current ? { ...current, follow } : current));
    },
    /** Why the last load failed (the Log has it in full), for the workspace's start notice. */
    lastFailure(): string | undefined {
      return lastLoadError;
    },
    updateWorkspaceBuild(imageSha256: string | null) {
      setWorkspaceBoot((current) => (current ? { ...current, imageSha256: imageSha256 ?? undefined } : current));
    },
    /** The open workspace boots again without restoring its checkpoint, this once. */
    async coldBoot() {
      if (!workspaceBoot()) return;
      coldOnce = true;
      try {
        await reload('Cold boot at');
      } finally {
        coldOnce = false;
      }
    },
    async closeWorkspace() {
      if (!status() && !workspaceBoot()) return;
      await runJob('Closing emulator', { group: 'emulator' }, async () => {
        releaseHeldKeys();
        await options.stopSession?.();
        setWorkspaceBoot(undefined);
        verifiedFlash = undefined;
        setStartupPrepatched(undefined);
        setStatus(undefined);
        setInfo(undefined);
        setSource(undefined);
        setEmulatorGeneration((n) => n + 1);
        clearInventory();
      });
    },
    status,
    emulatorLoaded,
    paused,
    source,
    booting,
    knownDevice,
    watching,
    bootRuntime,
    defaultRuntime,
    bootDsp,
    defaultDsp,
    loadOnStart,
    resumeOn,
    defaultRestore,
    chooseDefaultRestore,
    workspaceOpen: () => !!workspaceBoot(),
    info,
    emulatorGeneration,
    runtimeHere,
    runtimePending,
    dspHere,
    dspIsPending,
    chooseRuntime,
    chooseDsp,
    chooseLoadOnStart,
    chooseResume,
    toggleWatching,
    update,
    applyLaunch,
    pollSource,
    bootPath,
    openFirmware,
    reload,
    reloadWithRuntime,
    refreshAfterFlash,
    reloadModules,
    pause: () => setEmulatorPaused(true),
    resume: () => setEmulatorPaused(false),
    reset,
  };
}
