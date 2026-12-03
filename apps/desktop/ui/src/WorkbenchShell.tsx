import { targetKey } from '@digi/workbench-core/transfer/session-core.ts';
import { watchOpenModule } from './shell/open-module';
import AboutDialog from './shell/AboutDialog';
import { BoardCache } from './shell/board-cache';
import { warmBoardCache } from './shell/board-warmup';
import { createSceneWarmer } from './shell/about-loader';
import { aboutPreview } from './shell/about-preview';
import { createScenePreparer } from './shell/about-prep';
import type { PreparedScene } from './shell/about-scene';
import mark from '@digi/workbench-core/ui/brand/digikit-mark.svg?raw';
import {
  For,
  Match,
  Show,
  Switch,
  lazy,
  Suspense,
  createEffect,
  createMemo,
  createSignal,
  onCleanup,
  onMount,
  untrack,
} from 'solid-js';
import { emulatedClock, emuMidiSink, identifyDevice, RuntimeEvents, type EmuStatus } from '@digi/dk-session';
import CopyErrorButton from '@digi/workbench-core/ui/components/CopyErrorButton.tsx';
import ModulePageView from '@digi/workbench-core/ui/module-ui/ModulePageView.tsx';
import { hasModuleEntry } from '@digi/workbench-core/module-ui/module-page-tabs.ts';
import { moduleFilePage, moduleFilePages } from './module-file-pages';
import { runtimeModulePages } from './runtime-module-pages';
import { modulePageLoaders } from './module-page-loaders';
import { createDeviceChannelFactory } from '@digi/workbench-core/module-ui/device-channel-factory.ts';
import type { ModuleChannelFactory } from '@digi/workbench-core/module-ui/module-channel-factory.ts';
import {
  createModulePageRegistry,
  type ModulePageLoaders,
} from '@digi/workbench-core/module-ui/module-page-registry.ts';
import LivePanel, { type LivePanelApi } from '@digi/workbench-core/ui/components/LivePanel.tsx';
import { defaultFaceplate, panels } from '@digi/workbench-core/data/faceplates.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { runHostFixture } from '@digi/workbench-core/audition/host-fixture.ts';
import type { NativeAudioStatus } from '@digi/workbench-core/runtime/runtime.ts';
import { bootingStatus } from './boot-core';
import { createBootMonitor } from './boot-monitor';
import { bumpCardRefresh, cardRefresh } from './card-state';
import CardPanel from './CardPanel';
import WorkspaceMenu, { type WorkspaceMenuApi } from './WorkspaceMenu';
import WorkspaceDraftDialog from './WorkspaceDraftDialog';
import WorkspaceNotice from './WorkspaceNotice';
import { detectPlatform } from '@digi/workbench-core/platform.ts';
import { modulesLoaded } from './emulator/modules-loaded';
import { createWorkspace } from './workspace';
import { createWorkspaces } from './workspaces';
import { createWorkspaceConfirm } from './workspace-confirm';
import type { LeaveChoice } from './workspace-decisions';
import type { SlowChoice } from './workspace-leave';
import WorkspaceConfirm from './WorkspaceConfirm';
import { connectionView } from '@digi/workbench-core/transfer/connection-core.ts';
import { sameTarget, targetLabel } from '@digi/workbench-core/transfer/target.ts';
import { createTargetHealth } from './target-health';
import type { SpanRecording } from './span-recording';
import type { PerformanceView } from './PerformancePanel';
import { createSavedPerformance } from './saved-performance';
import { createUtilizationHistory, type UtilizationPoint } from './utilization-history';
import { percent } from './device-health';
import type { Page } from './page-core';
import ScreenFocusView from '@digi/workbench-core/ui/screen/ScreenFocusView.tsx';
import { createScreenFocus } from '@digi/workbench-core/ui/screen/screen-focus.ts';
import { createScreenFrame } from '@digi/workbench-core/ui/screen/screen-frame.ts';
import { markStartup, startupLine, startupMarks } from './startup-timing';
import { failureEntry, healthChanges, healthStart } from './log-core';
import { createWorkbenchEmulator } from './emulator/emulator';
import { themes, palettes, type Appearance } from './appearance';
import { syncAppIcon } from './app-icon';
import { createLogFollow, followSession, type FollowEnv } from './log-follow';
import { createDkProfLoader } from './dkprof-env';
import { createDeviceNames, createEmulatorNames, selectedSymbolImage } from './log-names-backend';
import { emulatorFollowable, windowShown } from './log-follow-core';
import type { DesktopApps } from './desktop-app';
import InstrumentDock from './InstrumentDock';
import LayoutSettings from './LayoutSettings';
import { createAnalyzerFeed } from './analyzer/analyzer-feed';
import { bindWorkspaceLayout, type WorkspaceLayout } from './workspace-layout';
import { isPaneCommand, isViewCommand } from './view-commands';
import KeyboardShortcuts from './KeyboardShortcuts';
import { underrunRate, type UnderrunReading } from './underrun-rate';
import type { Instrument } from './dock-layout';
import DspPage from './dsp/DspPage';
import { keyValueJournal } from '@digi/workbench-core/audition/test-project.ts';
import type { AuditionTarget } from './dsp/Audition';
import LogPanel from './LogPanel';
import ImportedFolderSetting from './ImportedFolderSetting';
import DefaultModules from '@digi/workbench-core/ui/firmware/DefaultModules.tsx';
import FirmwareSymbols from './FirmwareSymbols';
import FirmwareCatalog, { type CatalogSelection } from './FirmwareCatalog';
import Segmented from '@digi/workbench-core/ui/components/Segmented.tsx';
import type { Host } from '@digi/workbench-core/host/host.ts';
import SidePanels from './SidePanels';
import TitleBar from './TitleBar';
import RemotePage from './remote/RemotePage';
import RemoteAudio from './remote/RemoteAudio';
import { createRemoteAudio } from './remote/audio';
import type { WorkerFactory } from '@digi/workbench-core/workers.ts';
import { useFirmwareApp, useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { audioProcessorLabel, dspLine } from './dsp-core';
import { running as flashRunning } from '@digi/workbench-core/firmware/firmware-core.ts';
import FirmwarePage from '@digi/workbench-core/ui/firmware/FirmwarePage.tsx';
import RunControls from './RunControls';
import { keyOf } from './run-menu-items';
import { isBrowserChord, resolveShortcut, type ShortcutId } from './shortcuts';
import { createPrefs } from './prefs';
import { bindWorkspaceMenu } from './emulator/workspace-menu-actions';
import { bindQuit } from './workspace-quit';
import Navigation from './shell/Navigation';
import StatusBar from './shell/StatusBar';
import TransferPage from '@digi/workbench-core/ui/transfer/TransferPage.tsx';
import { targetOps } from '@digi/workbench-core/target-ops/session-store.ts';
import FilesPage from '@digi/workbench-core/ui/files/FilesPage.tsx';
import { cardLine, folderFiles, startCard, type CardStatus } from '@digi/workbench-core/runtime/cards.ts';
import type { ControllerJob } from '@digi/workbench-core/jobs/jobs-core.ts';
import { isCancelled } from '@digi/workbench-core/modules/backend.ts';
import { JobBusyError } from '@digi/workbench-core/jobs/jobs.ts';

const SIDEBAR_KEY = 'digikit.sidebar';

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

const PerformancePanel = lazy(() => import('./PerformancePanel'));
const AnalyzerPanel = lazy(() => import('./analyzer/AnalyzerPanel'));

export interface WorkbenchShellOptions {
  /** The channel of a loaded module instance. The default is the device's; the preview simulates one. */
  moduleChannels?: ModuleChannelFactory;
  /** The module pages to load. The default is the pages of the modules in this checkout; the preview adds the fixtures'. */
  modulePageLoaders?: ModulePageLoaders;
  initialPage?: Page;
  browserPreview?: boolean;
  logSources?: Pick<FollowEnv, 'emulator' | 'device'>;
  initialDockHeight?: number;
  /** The preview only: utilization samples the emulator history starts with (a minute of readings without the wait). */
  utilizationSeed?: (now: number) => UtilizationPoint[];
}

export default function WorkbenchShell(
  props: WorkbenchShellOptions & {
    appearance: Appearance;
    host: Host;
    analyzerWorkers: WorkerFactory<'analyzer'>;
    tools: Pick<DesktopApps, 'dock' | 'log' | 'logWriter' | 'emulatorActions' | 'setDockVisible'>;
  },
) {
  const app = useTransferApp();
  syncAppIcon({
    host: props.host,
    root: document.documentElement,
    theme: props.appearance.theme,
    palette: props.appearance.palette,
  });
  onCleanup(app.connection.dispose);
  const fw = useFirmwareApp();
  const { dock, log, logWriter, emulatorActions, setDockVisible } = untrack(() => props.tools);
  const { logEvent, logInput } = logWriter;
  const savedPerformance = createSavedPerformance();
  // the preview starts with a dock of this height
  if (props.initialDockHeight) dock.setHeight(props.initialDockHeight);
  const { emulatorSession, lastMidiPort, lastMidiSession, target } = app.target;
  const { busy, currentJob, jobs, runJob, syncControllerJob } = app.jobs;
  const flashRun = fw.state.run;
  const [controllerJob, setControllerJob] = createSignal<ControllerJob | null>(null);
  const boardCache = new BoardCache();
  const warmScene = createSceneWarmer();
  const scenePreparer = createScenePreparer<PreparedScene>({
    create: () =>
      import('./shell/about-scene').then((m) => m.prepareAboutScene({ root: document.documentElement, svg: mark })),
    destroy: (prepared) => prepared.destroy(),
  });
  onCleanup(scenePreparer.dispose);
  const prepareAbout = () => {
    warmScene();
    scenePreparer.prepare();
  };
  const [error, setError] = createSignal('');
  const [reloadNote, setReloadNote] = createSignal('');
  const [now, setNow] = createSignal(Date.now());
  const [load_, setLoad] = createSignal<NativeAudioStatus['load']>();
  const [audio, setAudio] = createSignal<NativeAudioStatus>();
  const [rate, setRate] = createSignal<number>();
  const [underrunsPerMinute, setUnderrunsPerMinute] = createSignal<number>();
  const [dockDrag, setDockDrag] = createSignal(false);
  const [page, setPage] = createSignal<Page>(props.initialPage ?? 'run');
  const [moduleId, setModuleId] = createSignal('');
  const [firmwareTab, setFirmwareTab] = createSignal<'flash' | 'catalog'>('flash');
  const [catalogSelection, setCatalogSelection] = createSignal<CatalogSelection>();
  const [fromProfile, setFromProfile] = createSignal(false);
  function openCatalog(selection: CatalogSelection) {
    setCatalogSelection(selection);
    setFromProfile(selection.path !== undefined && selection.entry !== undefined);
    setFirmwareTab('catalog');
    setPage('firmware');
  }
  const filePages = moduleFilePages(app);
  const runtimePage = runtimeModulePages(
    app,
    props.moduleChannels ?? createDeviceChannelFactory(app, (files) => props.host.fs.saveFiles(files)),
    createModulePageRegistry(props.modulePageLoaders ?? modulePageLoaders),
    (id, schema, definition, channel, imported) => moduleFilePage(app, id, { schema, channel, definition, imported }),
    app.env.library.importedPage?.bind(app.env.library),
  );
  const modulePages = createMemo(() => {
    if (app.target.switching() || app.target.libraryOnly()) return [];
    return app.inventory.modules().flatMap((module) => {
      const { name } = module;
      const view = runtimePage(module) ?? filePages.get(name);
      return view && hasModuleEntry(view.descriptor) ? [{ id: name, name: view.descriptor.name, view }] : [];
    });
  });
  function openModule(id: string) {
    setModuleId(id);
    setPage('module');
  }
  const modulePage = () => modulePages().find((item) => item.id === moduleId())?.view;
  watchOpenModule(
    {
      target: () => targetKey(app.target.target()),
      switching: app.target.switching,
      inventory: app.inventory,
      hasPage: (module) => module.uiInstance !== undefined || filePages.get(module.name) !== undefined,
    },
    () => (page() === 'module' ? { id: moduleId() } : undefined),
    () => setPage('transfer'),
  );
  const [card, setCard] = createSignal<CardStatus>();
  let live: LivePanelApi | undefined;
  const screenFrame = createScreenFrame();
  let folderInput: HTMLInputElement | undefined;
  let lastAudio: { produced: number; wall: number } | undefined;
  let underruns: UnderrunReading[] = [];
  let health = healthStart();

  /** Log a guest fault, stall or DSP halt when it starts (the app polls the status; it gets no events from the controller). */
  const watchHealth = (reading: Parameters<typeof healthChanges>[1]) => {
    const seen = healthChanges(health, reading);
    health = seen.health;
    seen.entries.forEach(logInput);
  };

  const { runtime, outsideApp, buildInfo, signal, firmware } = createWorkbenchEmulator({
    host: untrack(() => props.host),
    actions: emulatorActions,
    pollAudio: () => pollAudio(),
    pollHealth: () => pollHealth(),
    storage: app.storage,
    jobs: app.jobs,
    target: app.target,
    connection: app.connection,
    systemPackage: fw.env.systemPackage && {
      read: fw.env.systemPackage,
      session: emulatorSession,
    },
    workspaces: () => workspace,
    modulesLoaded: async () => {
      const session = await emulatorSession();
      return modulesLoaded(session, new RuntimeEvents(session, session.clock));
    },
    installer: fw.defaults.installer,
    ticked: fw.defaults.tickedFor,
    refreshServices: (device, stop) => app.backend.refreshServices(device, () => {}, 'emulator', stop),
    logWriter,
    showSnapshot: (snapshot) => live?.show(snapshot),
    releaseHeldKeys: () => live?.releaseAll(),
    setError,
    setReloadNote,
    watchSnapshotError: (error) => watchHealth({ error }),
    resetHealth: () => (health = healthStart()),
    controllerBusy: () => controllerJob() !== null,
    setBrowseDevice: app.state.setBrowseDevice,
    clearInventory: app.inventory.clear,
    bumpCardRefresh,
  });

  const {
    status,
    emulatorLoaded,
    paused,
    booting,
    knownDevice,
    info,
    emulatorGeneration,
    dspHere,
    reload,
    reloadModules,
    reset,
  } = firmware;

  // a memo: `status` is set once per display frame, and the panels must hear of a change of this value only
  const sidePanelsShown = createMemo(() => page() === 'run');
  // the dock and the inspector belong to the workspace pages: the device and the DSP checks
  const workspacePage = createMemo(() => page() === 'run' || page() === 'dsp');
  createEffect(() => setDockVisible(workspacePage()));
  const logOpen = () => workspacePage() && dock.shows('Log');
  const performanceOpen = () => workspacePage() && dock.shows('Performance');
  // the Log on screen: what arrives is seen
  createEffect(() => logOpen() && log.markSeen());
  const selected = createMemo(() =>
    targetOps(app.target, { pause: async () => firmware.pause(), resume: async () => firmware.resume(), reset }),
  );
  const isEmulator = () => selected().target.kind === 'emulator';
  // one capture stream and worker for the Scope and the Spectrum; it runs only while a pane shows one of them
  const analyzerFeed =
    props.host.analyzer &&
    createAnalyzerFeed({
      host: props.host.analyzer,
      workers: props.analyzerWorkers,
      target: () => selected().target,
      active: () => workspacePage() && (dock.shows('Scope') || dock.shows('Spectrum')),
    });
  const targetBusy = createMemo(() => busy('target'));
  const emulatorBusy = createMemo(() => busy('emulator') || !!booting());
  const emulatorDspDisabled = createMemo(() => info()?.dsp?.enabled === false);
  const safeBootWarning = createBootMonitor({
    binding: selected,
    enabled: () =>
      !app.target.switching() &&
      !app.target.libraryOnly() &&
      !targetBusy() &&
      !flashRunning(flashRun()) &&
      (!isEmulator() || (emulatorLoaded() && !paused() && !emulatorBusy())),
    generation: emulatorGeneration,
    push: logWriter.logInputs,
    shown: windowShown,
  });
  const journal = keyValueJournal(app.storage);
  const remoteAudio = untrack(() =>
    props.host.ports.audio ? createRemoteAudio(props.host.ports.audio, () => app.env.targets.ports()) : undefined,
  );
  const audition = createMemo<AuditionTarget | string | undefined>(() => {
    const warning = safeBootWarning();
    if (warning) return warning;
    const capture = props.host.dspCapture;
    if (!capture) return;
    if (app.target.switching() || targetBusy()) return 'Wait for the selected target to connect.';
    const binding = selected();
    if (binding.target.kind === 'none' || app.target.libraryOnly()) return 'Select an emulator or MIDI target.';
    const saveWav = (bytes: Uint8Array, name: string) => props.host.fs.saveLog(bytes, name, 'file');
    const listScenarios = props.host.dspQuality?.listTargetScenarios;
    const checkTakes = props.host.dspQuality?.checkTakes;
    if (binding.target.kind === 'midi') {
      if (!remoteAudio) return 'USB audio capture is unavailable.';
      return {
        binding,
        capture,
        saveWav,
        listScenarios,
        checkTakes,
        publishRun: props.host.dspQuality?.targetFixture,
        openRunFolder: (run) => props.host.shell.openRunFolder(run),
        provision: {
          rows: async () => {
            const { port } = await (await binding.session()).info();
            return (await app.backend.list(port, () => {})).modules;
          },
          install: (ids) => app.backend.install(ids, () => {}),
          addToBootSelection: (paths) => app.backend.addToBootSelection(paths, () => {}),
        },
        journal,
        midi: props.host.ports.midi,
        source: { kind: 'usb', selected: () => remoteAudio.state() },
      };
    }
    emulatorGeneration();
    if (!emulatorLoaded() || paused() || emulatorBusy()) return 'Start or resume the emulator.';
    if (emulatorDspDisabled()) return 'Start the emulator with DSP enabled.';
    const activeRuntime = runtime();
    const session = activeRuntime?.captureSession?.();
    if (session === undefined) return 'Emulator master PCM capture is unavailable.';
    const check = () => {
      binding.check();
      if (emulatorBusy() || runtime() !== activeRuntime || activeRuntime?.captureSession?.() !== session)
        throw new Error('The running emulator changed.');
    };
    return {
      binding: {
        ...binding,
        check,
        beforeLeave(release) {
          check();
          const detach = binding.beforeLeave(release);
          try {
            const detachRuntime = activeRuntime?.beforeCaptureSessionLeave?.(session, release);
            return () => {
              detachRuntime?.();
              return detach();
            };
          } catch (error) {
            detach();
            throw error;
          }
        },
      },
      capture,
      saveWav,
      listScenarios,
      checkTakes,
      journal,
      midi: emuMidiSink((method, params) => props.host.rpc.call(method, params ?? {}, session)),
      source: { kind: 'emulator', session },
      playbackClock: (signal) =>
        emulatedClock(async () => {
          signal.throwIfAborted();
          check();
          return props.host.rpc.call<EmuStatus>('status', {}, session);
        }),
    };
  });
  const connectionState = createMemo(() => app.connection.connection().state);
  const symbolSource = () =>
    app.target.switching() || busy('target') || (isEmulator() && !emulatorLoaded()) ? undefined : selected();
  createEffect(() => {
    if (!isEmulator()) untrack(() => live?.releaseAll());
  });
  const connection = () => connectionView(app.connection.connection(), targetLabel(target()));
  const remoteHealth = createTargetHealth(
    selected,
    () => !app.target.switching() && !busy('target') && app.connection.connection().state === 'connected',
  );
  const utilization = createUtilizationHistory(selected, remoteHealth, Date.now, props.utilizationSeed);
  // a memo, so its readers re-run only when the id changes
  const device = createMemo(() => {
    const d = knownDevice();
    return d !== undefined && Object.hasOwn(panels, d) ? d : defaultFaceplate;
  });
  // The focus holds on the Run page of the emulator for one device; leaving either ends it.
  const screenFocus = createScreenFocus(() => (page() === 'run' && isEmulator() ? device() : undefined));
  const panel = () => panels[device()];
  const audioProcessor = () =>
    audioProcessorLabel(registry.ids.includes(device()) ? registry.get(device()) : undefined);
  const inventoryConnected = createMemo(() => connectionState() === 'connected');
  // Keep loaded modules available to the shell while Transfer is closed. Transfer's own
  // read publishes to the same inventory when it is open.
  createEffect(() => {
    const current = target();
    cardRefresh();
    inventoryConnected();
    if (
      page() === 'transfer' ||
      busy('target') ||
      app.target.libraryOnly() ||
      app.target.switching() ||
      current.kind === 'none' ||
      (current.kind === 'emulator' && paused()) ||
      untrack(connectionState) === 'noruntime'
    )
      return;
    const binding = app.target.bindSession();
    void app.inventory.refresh(async () => {
      const session = await binding.session();
      const info = await session.info(true);
      binding.check();
      return { session, info };
    });
  });
  const pollAudio = async () => {
    try {
      const a = await runtime()?.nativeAudio?.();
      if (signal.aborted) return;
      setAudio(a);
      watchHealth({ halted: a?.halted ?? null });
      const counted = underrunRate(
        underruns,
        a?.sink && a.session_wall_seconds !== undefined
          ? { events: a.sink.underrun_events, wall: a.session_wall_seconds }
          : undefined,
      );
      underruns = counted.history;
      setUnderrunsPerMinute(counted.perMinute);
      const produced = a?.source_audio_seconds,
        wall = a?.session_wall_seconds;
      if (produced === undefined || wall === undefined || wall <= 0) {
        lastAudio = undefined;
        setRate(undefined);
        return;
      }
      if (!lastAudio || produced < lastAudio.produced || wall < lastAudio.wall) setRate(undefined);
      else if (wall > lastAudio.wall) setRate((produced - lastAudio.produced) / (wall - lastAudio.wall));
      lastAudio = { produced, wall };
    } catch {
      /* a replaced session has no audio status */
    }
  };

  /** The heartbeat, once a second: a stalled main loop shows nowhere else. */
  let readingHealth = false;
  const pollHealth = async () => {
    setNow(Date.now());
    if (readingHealth) return;
    readingHealth = true;
    const history = utilization();
    try {
      const s = await runtime()?.controllerStatus?.();
      if (signal.aborted) return;
      setLoad(s?.load);
      history.emulator(s?.load);
      if (s?.heartbeat) watchHealth({ stalled: s.heartbeat.stalled, stallMs: s.heartbeat.stall_ms });
      setControllerJob(s?.job ?? null);
      syncControllerJob(s?.job, () => void runtime()?.cancelJob?.());
    } catch {
      if (!signal.aborted) {
        setLoad(undefined);
        history.emulator(null);
      }
    } finally {
      readingHealth = false;
    }
  };

  // an error banner goes away by itself after 8 s, unless the message changed meanwhile
  createEffect(() => {
    const text = error();
    if (!text) return;
    const timer = window.setTimeout(() => setError((current) => (current === text ? '' : current)), 8000);
    onCleanup(() => window.clearTimeout(timer));
  });

  const [performanceView, setPerformanceView] = createSignal<PerformanceView>('Utilization');
  const [spanRecording, setSpanRecording] = createSignal<SpanRecording>();
  // an instrument is asked for from another page: the dock shows it on the device page
  const showInDock = (instrument: Instrument) => {
    if (!workspacePage()) setPage('run');
    dock.show(instrument);
  };
  const showPerformance = (view: PerformanceView) => {
    setPerformanceView(view);
    showInDock('Performance');
  };
  const showCaptureControls = (view?: PerformanceView) => showPerformance(view ?? performanceView());
  const showProfile = () => {
    setPage('run');
    dock.setInspectorTab('profile');
    dock.setInspectorOpen(true);
  };
  let captureInput: HTMLInputElement | undefined;
  const openCapture = async (file: Pick<File, 'name' | 'text'>) => {
    const capture = await savedPerformance.open(file);
    if (!capture || capture !== savedPerformance.current()) return;
    showProfile();
    showCaptureControls(capture.dsp ? 'DSP blocks' : capture.trace ? 'Timeline' : 'Spans');
  };
  const workspaceHost = untrack(() => props.host.workspaces);
  // the layout owner (bound below, once the workspace exists) is what Save, Close and quit reach through this
  let layoutOwner: WorkspaceLayout | undefined;
  const layoutLink: WorkspaceLayout = {
    flush: () => layoutOwner?.flush() ?? Promise.resolve(),
    duringSaveAs: (save) => (layoutOwner ? layoutOwner.duringSaveAs(save) : save()),
  };
  const workspaceConfirm = createWorkspaceConfirm();
  const workspaces = workspaceHost && createWorkspaces({ storage: app.storage, host: workspaceHost });
  const workspace =
    workspaceHost &&
    workspaces &&
    createWorkspace({
      layout: layoutLink,
      host: workspaceHost,
      pickFirmware: (start) => props.host.emu.pickSyx(start),
      firmware,
      jobs: app.jobs,
      logJob: app.env.logJob,
      announce: setReloadNote,
      workspaces,
      selectEmulator: () => app.target.selectTarget({ kind: 'emulator' }),
      hardware: {
        read: async (port) => {
          if (port && !sameTarget(app.target.target(), { kind: 'midi', port }))
            await app.target.selectTarget({ kind: 'midi', port });
          const identity = await identifyDevice(await app.target.session(), registry);
          return {
            model: identity.id,
            os: identity.os,
            runtime: identity.runtime ?? undefined,
            imageId: identity.info?.image_id ?? undefined,
          };
        },
      },
      selectTarget: app.target.selectTarget,
      target: {
        current: app.target.target,
        device: () => {
          const state = app.connection.connection();
          return state.state === 'connected' ? state.device.id : undefined;
        },
      },
      confirm: workspaceConfirm.ask,
      decide: (prompt) =>
        workspaceConfirm.choose<LeaveChoice>(
          prompt.message,
          [
            { label: prompt.save, value: 'save' },
            { label: prompt.discard, value: 'discard', danger: true },
          ],
          'cancel',
        ),
      slow: (prompt) =>
        workspaceConfirm.choose<SlowChoice>(
          prompt.message,
          [
            { label: prompt.leave, value: 'leave', danger: true },
            { label: prompt.wait, value: 'wait' },
          ],
          'cancel',
        ),
      // not while the target switches: the workspace's card and target are settling
      blocked: () => app.target.switching() || busy('target') || busy('emulator') || !!spanRecording()?.running(),
      openCapture,
      clearCapture: savedPerformance.returnToLive,
    });
  const platform = detectPlatform();
  // the native menu owns its keys on macOS in the app; the browser preview has none (browserPreview)
  const nativeMenu = platform === 'macos' && !props.browserPreview;
  let workspaceMenu: WorkspaceMenuApi | undefined;
  // a modal question (the draft dialog, the confirm) is open: the native workspace actions wait behind it
  const modalOpen = () => !!workspace?.draft() || !!workspaceConfirm.question();
  // the Workspace menu shows for every target on every page; it waits while the target switches
  const workspaceMenuVisible = () => !app.target.switching();
  let workspaceActions: ReturnType<typeof bindWorkspaceMenu> | undefined;
  if (workspace && workspaceHost && untrack(() => props.host.emu.inApp())) {
    workspaceActions = bindWorkspaceMenu({
      host: workspaceHost,
      actions: workspace,
      enabled: () => workspaceMenuVisible() && !workspace.disabled() && !modalOpen(),
      rename: () => workspaceMenu?.rename(),
      report: setError,
    });
  }
  if (workspace && workspaceHost) bindQuit({ host: workspaceHost, decide: workspace.quit, report: setError });
  // the layout of the open workspace, kept in its own file; the View commands of the native menu (macOS)
  if (workspace && workspaceHost) {
    layoutOwner = bindWorkspaceLayout({
      host: workspaceHost,
      dock,
      root: () => workspace.saved()?.root,
      report: (text) => logEvent('emulator', 'info', text),
      debug: (text) => console.debug(text),
    });
    onMount(() => {
      let stop: (() => void) | undefined;
      let gone = false;
      void workspaceHost
        .onViewAction?.((action) => (isViewCommand(action) || isPaneCommand(action)) && commands[action]())
        .then((unlisten) => (gone ? unlisten() : (stop = unlisten)))
        .catch((error: unknown) => setError(String(error)));
      onCleanup(() => {
        gone = true;
        stop?.();
      });
    });
  }
  // Default Modules… in the Modules menu: the Settings page, scrolled to the section
  const showDefaultModules = () => {
    setPage('settings');
    requestAnimationFrame(() =>
      document.getElementById('settings-new-workspaces')?.scrollIntoView({ block: 'start', behavior: 'smooth' }),
    );
  };
  // The panel toggles of the title bar.
  const { readPref, writePref } = createPrefs(untrack(() => app.storage));
  const [sidebarOpen, setSidebarOpen] = createSignal(readPref(SIDEBAR_KEY) !== 'closed');
  const toggleSidebar = () => {
    const next = !sidebarOpen();
    setSidebarOpen(next);
    writePref(SIDEBAR_KEY, next ? 'open' : 'closed');
  };
  const toggleInstruments = dock.toggle;
  const toggleInspector = dock.toggleInspector;
  // the check marks of the native View menu follow the panes, whichever way they changed
  createEffect(() => {
    const checks = { sidebar: sidebarOpen(), instruments: dock.open(), inspector: dock.inspectorOpen() };
    void workspaceHost?.setViewChecks?.(checks).catch((error: unknown) => setError(String(error)));
  });
  const emulatorFree = () => isEmulator() && !app.target.switching() && !busy('emulator');
  const canPause = () => !!status() && !app.target.switching() && !busy('emulator') && !!selected().run.pause;
  const togglePause = () => void runControl(paused() ? 'resume' : 'pause');
  // The in-app commands by id (shortcuts.ts). A workspace command is the native menu's on macOS: it never gets here from a key.
  const commands: Record<ShortcutId, () => void> = {
    reload: () => emulatorFree() && void reload('Reloaded at'),
    'cold-boot': () => emulatorFree() && firmware.workspaceOpen() && !!status() && void firmware.coldBoot(),
    'rebuild-modules': () => emulatorFree() && void reloadModules(),
    pause: () => isEmulator() && canPause() && togglePause(),
    instruments: toggleInstruments,
    sidebar: toggleSidebar,
    inspector: toggleInspector,
    new: () => workspaceActions?.run('new'),
    open: () => workspaceActions?.run('open'),
    save: () => workspaceActions?.run('save'),
    'save-as': () => workspaceActions?.run('save-as'),
    rename: () => workspaceActions?.run('rename'),
    close: () => workspaceActions?.run('close'),
    attach: () => workspaceActions?.run('attach'),
    'use-layout-default': dock.saveDefault,
    'reset-layout': dock.reset,
  };
  const typing = (target: EventTarget | null) =>
    target instanceof HTMLElement && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName));
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape' && screenFocus.focused()) {
      screenFocus.exit();
      return;
    }
    // the webview's own reload and zoom chords never reach it; our command is dispatched only below
    const chord = isBrowserChord(e, platform);
    if (chord) e.preventDefault();
    // a modal question, a text field or an open menu keeps its keys
    if (modalOpen() || aboutOpen() || typing(e.target) || document.querySelector(':popover-open')) return;
    const id = resolveShortcut(e, platform, nativeMenu);
    if (!id) return;
    // the preview in a browser keeps the browser's own reload outside the emulator page
    if (
      props.browserPreview &&
      (id === 'reload' || id === 'cold-boot' || id === 'rebuild-modules') &&
      (page() !== 'run' || !isEmulator())
    )
      return;
    e.preventDefault();
    commands[id]();
  };
  onMount(() => {
    // About opens at the window size: generate its board once the shell is idle.
    const cancelWarmup = warmBoardCache({
      cache: boardCache,
      size: () => ({ width: document.documentElement.clientWidth, height: document.documentElement.clientHeight }),
    });
    onCleanup(cancelWarmup);
  });
  onMount(() => {
    // The first render of the shell: the start-up timing line, once.
    markStartup('dk:render');
    const line = startupLine(startupMarks());
    if (line) logEvent('firmware', 'info', line);
  });
  onMount(() => window.addEventListener('keydown', onKey));
  onCleanup(() => window.removeEventListener('keydown', onKey));

  const runControl = async (op: 'pause' | 'resume') => {
    try {
      await selected().run[op]?.();
    } catch (error) {
      setError(message(error));
    }
  };
  const saveDiagnostics = async () => {
    try {
      const r = runtime();
      const report = await r?.diagnostics();
      if (!r?.saveDiagnostics || !report) return;
      const path = await r.saveDiagnostics(
        `digiemu-${report.device}-diagnostics.json`,
        JSON.stringify(report, null, 2),
      );
      setReloadNote(`Diagnostics saved to ${path}.`);
      logEvent('emulator', 'info', `diagnostics saved to ${path}`);
    } catch (e) {
      setError(`Diagnostics failed. ${message(e)}`);
      logInput(failureEntry('emulator', 'diagnostics', message(e)));
    }
  };
  // `?about=1` opens About at startup (previews and screenshots); `?about-still=t,wave` freezes its scene.
  const [aboutOpen, setAboutOpen] = createSignal(aboutPreview(location.search).open);
  const openRepository = async () => {
    try {
      await props.host.shell.openRepository();
    } catch (e) {
      setError(`Repository open failed. ${message(e)}`);
      logInput(failureEntry('emulator', 'open repository', message(e)));
    }
  };
  const chooseSamples = async (list: FileList | null) => {
    const cards = runtime()?.cards;
    if (!cards || !list) return;
    const files = folderFiles(Array.from(list));
    if (folderInput) folderInput.value = '';
    if (files.length === 0) {
      setCard({ state: 'error', message: 'No files in that folder.' });
      logEvent('card', 'error', 'sample folder: no files in that folder');
      return;
    }
    try {
      await runJob(
        'Loading the sample card',
        { group: 'emulator', cancel: () => void runtime()?.cancelJob?.() },
        async () => {
          await startCard(cards, files, (done, total) =>
            setCard({ state: 'working', message: `Sending samples (${done}/${total})`, fraction: 0 }),
          );
          while (true) {
            const s = await cards.status();
            setCard(s);
            if (s.state !== 'working') {
              logEvent('card', s.state === 'error' ? 'error' : 'info', cardLine(s));
              break;
            }
            await new Promise((r) => setTimeout(r, 400));
          }
        },
      );
    } catch (e) {
      if (e instanceof JobBusyError) return;
      if (isCancelled(e)) {
        setReloadNote('Sample load cancelled.');
        logEvent('card', 'info', 'sample folder: cancelled');
        return;
      }
      setCard({ state: 'error', message: message(e) });
      logInput(failureEntry('card', 'sample folder', message(e)));
    }
  };

  const logKey = keyOf('instruments', platform);
  // the runtime logs of the emulator and of the device on the MIDI port chosen last (nothing is read while the emulator is paused)
  const dkprof = createDkProfLoader(props.host);
  const logFollow = createLogFollow({
    follow: log.followOn,
    push: logWriter.logInputs,
    flashing: () => flashRunning(flashRun()),
    shown: windowShown,
    drawerOpen: logOpen,
    emulator: props.logSources?.emulator ?? {
      running: () => emulatorFollowable(status(), paused(), !!booting()),
      session: async () => followSession(await emulatorSession()),
      makeNames: () => createEmulatorNames(props.host, dkprof),
    },
    device: props.logSources?.device ?? {
      port: lastMidiPort,
      session: async () => followSession(await lastMidiSession()),
      present: async () => (await app.env.targets.ports()).includes(lastMidiPort() ?? ''),
      makeNames: () => createDeviceNames(props.host, dkprof),
    },
  });

  const phase = () => {
    const s = status();
    if (!s) return '';
    if (s.frame_revision === 0) return 'booting';
    return s.frame_source === 'intro' ? 'startup display' : s.phase;
  };
  const sink = () => audio()?.sink ?? undefined;
  const statusLabel = () => {
    if (!isEmulator()) return connection().label;
    const boot = booting();
    if (boot) return bootingStatus(boot);
    if (!status()) return 'no firmware';
    return paused() ? 'paused' : phase() || 'running';
  };

  /** The Metrics view of the Performance instrument: what the emulator measures, polled once a second, and two test actions. */
  const metrics = (
    <div class="card-body metrics">
      <p class="poll">1 s poll</p>
      <Show when={!status()}>
        <p class="note">The emulator is not running.</p>
      </Show>
      <dl>
        <dt>Firmware</dt>
        <dd>{status() ? `${status()!.device} ${status()!.version} · ${phase()}` : '—'}</dd>
        <dt>Instructions</dt>
        <dd>{status()?.icount.toLocaleString() ?? '—'}</dd>
        <dt>{audioProcessor()}</dt>
        <dd>{dspLine(info()?.dsp, audioProcessor())}</dd>
        <dt>Audio output</dt>
        <dd>{audio()?.output_device ?? (audio()?.setup_needed ? 'no audio for this firmware' : '—')}</dd>
        <dt>Speed</dt>
        <dd>{rate() !== undefined ? `${rate()!.toFixed(2)}× real time (recent)` : '—'}</dd>
        <dt>Underruns</dt>
        <dd classList={{ warn: (sink()?.underrun_events ?? 0) > 0 }}>{sink()?.underrun_events ?? 0}</dd>
        <dt>DSP cost</dt>
        <dd>
          {typeof audio()?.dsp_tiers?.dsp_cpu_per_audio_s === 'number'
            ? `${audio()!.dsp_tiers!.dsp_cpu_per_audio_s!.toFixed(2)} CPU s / audio s`
            : '—'}
        </dd>
        <dt>Produced</dt>
        <dd>{audio() ? `${audio()!.source_audio_seconds.toFixed(2)} s` : '—'}</dd>
        <dt>CF load</dt>
        <dd>{load_() ? `${Math.round(load_()!.cf.real_pct)} %` : '—'}</dd>
        <dt title="Estimated load of the real chip. The model figure counts one cycle per instruction.">
          DSP load (est.)
        </dt>
        <dd>
          {load_()?.dsp
            ? `${Math.round(load_()!.dsp!.real_pct)} % est. (worst ${Math.round(load_()!.dsp!.real_high_pct)} %), model ${Math.round(load_()!.dsp!.model_pct)} %`
            : '—'}
        </dd>
        <dt title="Highest estimated DSP load since the meter reset.">DSP window peak</dt>
        <dd>{load_()?.dsp?.peak_pct !== undefined ? `${Math.round(load_()!.dsp!.peak_pct!)} % est.` : '—'}</dd>
      </dl>
      <Show when={reloadNote()}>
        <p class="note">{reloadNote()}</p>
      </Show>
      <Show when={card()}>
        <p class="note">{cardLine(card())}</p>
      </Show>
      <Show
        when={
          registry.ids.includes(device()) && registry.get(device()).capabilities.card === 'path-fs' && runtime()?.cards
        }
      >
        <div class="acts">
          <input
            ref={(el) => {
              folderInput = el;
              el.setAttribute('webkitdirectory', '');
            }}
            type="file"
            multiple
            hidden
            onChange={(e) => void chooseSamples(e.currentTarget.files)}
          />
          <button
            type="button"
            class="tb"
            disabled={!status() || busy('emulator')}
            title="Choose a +Drive folder. WAV file N plays on track N."
            onClick={() => folderInput?.click()}
          >
            Use +Drive Folder…
          </button>
        </div>
      </Show>
    </div>
  );

  const readings = () =>
    isEmulator() ? (
      metrics
    ) : (
      <div class="card-body metrics">
        <dl>
          <dt>CF load</dt>
          <dd>{percent(remoteHealth()?.cpu)}</dd>
          <dt>DSP load</dt>
          <dd>{percent(remoteHealth()?.dsp)}</dd>
          <dt>DSP peak</dt>
          <dd>{percent(remoteHealth()?.peak)}</dd>
          <dt>Last sample received</dt>
          <dd>{remoteHealth() ? new Date(remoteHealth()!.received).toLocaleTimeString() : '—'}</dd>
        </dl>
      </div>
    );

  const alertText = () =>
    outsideApp() ? 'This page is the desktop app’s console; start it with mise run workbench.' : error();

  return (
    <div
      class="console"
      classList={{ 'dock-dragging': dockDrag() }}
      style={{
        '--accent': panel().accent,
        '--func-legend': panel().func_legend,
      }}
    >
      <TitleBar
        frame={platform === 'macos' ? 'overlay' : 'native'}
        platform={platform}
        sidebarOpen={sidebarOpen()}
        instrumentsOpen={dock.open()}
        inspectorOpen={dock.inspectorOpen()}
        onToggleSidebar={toggleSidebar}
        onToggleInstruments={toggleInstruments}
        onToggleInspector={toggleInspector}
        emulatorDetail={status() ? `${status()!.device.toUpperCase()} ${status()!.version}` : undefined}
        onError={(m) => setError(m)}
        targetWorkspace={workspace}
        workspace={
          <Show when={workspaceMenuVisible() && workspace}>
            {(current) => (
              <WorkspaceMenu
                workspace={current()}
                platform={platform}
                targetKind={() => (isEmulator() ? 'emulator' : 'device')}
                watching={firmware.watching}
                firmwarePath={() => firmware.source()?.path}
                toggleWatching={firmware.toggleWatching}
                openFirmware={() => void firmware.openFirmware()}
                api={(api) => (workspaceMenu = api)}
              />
            )}
          </Show>
        }
        run={
          <Show when={isEmulator()}>
            <RunControls
              firmware={firmware}
              platform={platform}
              device={device()}
              busy={busy('emulator')}
              canPause={canPause()}
              hasCheckpoint={!!workspace?.saved()?.document.emulator?.card.checkpoint}
              checkpointMs={workspace?.saved()?.document.emulator?.resume?.savedMs}
              loaded={app.inventory.modules()}
              onTogglePause={togglePause}
              onSaveDiagnostics={() => void saveDiagnostics()}
              onEditDefaults={showDefaultModules}
            />
          </Show>
        }
      />
      <input
        ref={captureInput}
        type="file"
        hidden
        accept=".json,application/json"
        onChange={(event) => {
          const file = event.currentTarget.files?.[0];
          event.currentTarget.value = '';
          if (file) void openCapture(file);
        }}
      />

      <Show when={alertText()}>
        {(message) => (
          <p class="alert" role="alert">
            <span>{message()}</span>
            <CopyErrorButton class="tb" text={message()} />
            <Show when={error()}>
              <button type="button" class="dismiss" aria-label="Dismiss" onClick={() => setError('')}>
                ×
              </button>
            </Show>
          </p>
        )}
      </Show>

      <div class="shell">
        <Navigation
          open={sidebarOpen()}
          page={page()}
          modules={modulePages()}
          moduleId={moduleId()}
          onToggle={toggleSidebar}
          onNavigate={setPage}
          onOpenModule={openModule}
          onAbout={() => setAboutOpen(true)}
          onAboutHover={prepareAbout}
        />
        <AboutDialog
          open={aboutOpen()}
          version={buildInfo()?.version}
          repository={buildInfo()?.repository}
          onOpenRepository={() => void openRepository()}
          onClose={() => setAboutOpen(false)}
          mountScene={async (host) => {
            const prepared = await scenePreparer.take();
            const m = await import('./shell/about-scene');
            const { still } = aboutPreview(location.search);
            return m.mountAboutScene(host, {
              root: document.documentElement,
              svg: mark,
              reducedMotion: matchMedia('(prefers-reduced-motion: reduce)').matches,
              cache: boardCache,
              ...(prepared ? { prepared } : {}),
              ...(still ? { still } : {}),
            });
          }}
        />
        <div class="content">
          <Show when={workspace}>
            {(current) => (
              <>
                <WorkspaceNotice workspace={current()} onShowLog={() => showInDock('Log')} />
                <WorkspaceDraftDialog workspace={current()} />
                <WorkspaceConfirm confirm={workspaceConfirm} />
              </>
            )}
          </Show>
          {/* The faceplate stays mounted behind the Transfer and Remote pages: the emulator, its audio and the snapshot pump run on. */}
          <div class="emu-page" hidden={page() !== 'run'}>
            <Show when={isEmulator() && safeBootWarning()}>
              {(warning) => (
                <p class="alert" role="status">
                  {warning()}
                </p>
              )}
            </Show>
            <div class="emu-row">
              <main
                hidden={!isEmulator()}
                class="stage"
                aria-label={`${panel().name} front panel`}
                style={{ visibility: booting() && !knownDevice() ? 'hidden' : undefined }}
              >
                <Show when={screenFocus.focused()}>
                  <ScreenFocusView source={screenFrame} onRestore={screenFocus.exit} />
                </Show>
                <div class="surface" hidden={screenFocus.focused()}>
                  <LivePanel
                    panel={panel()}
                    screen={screenFrame}
                    onEnlarge={() => {
                      live?.releaseAll();
                      screenFocus.enter();
                    }}
                    runtime={runtime}
                    onError={(e) => setError(e)}
                    ref={(api) => (live = api)}
                  />
                </div>
              </main>
              <Show when={sidePanelsShown() && !isEmulator() && !app.target.switching() && selected()} keyed>
                {(source) => <RemotePage source={source} />}
              </Show>
            </div>
          </div>
          <Show when={page() === 'module'}>
            <Show
              when={modulePage()}
              keyed
              fallback={
                <p class="note" role="status">
                  This module is not loaded on {targetLabel(target())}.
                </p>
              }
            >
              {(view) => <ModulePageView page={view} current={() => modulePage() === view} />}
            </Show>
          </Show>
          <DspPage
            active={page() === 'dsp'}
            fs={props.host.fs}
            rig={props.host.dspQuality}
            runFixture={
              props.host.dspQuality?.targetFixture
                ? (module, device, { signal, onProgress }) =>
                    runHostFixture({
                      port: props.host.dspQuality!.targetFixture!,
                      devices: registry,
                      panel: (id) => panels[id],
                      module,
                      device,
                      signal,
                      onProgress,
                      sampleWasm: () => props.host.firmware.sampleWasm(),
                    })
                : undefined
            }
            audition={audition()}
            fixtureEmulator={isEmulator()}
            fixtureDevice={emulatorLoaded() ? status()?.device : undefined}
            workspace={workspace?.dspWorkspace()}
            workspaceBusy={workspace?.disabled()}
            saveDsp={workspace?.saveDsp}
            openTransfer={() => setPage('transfer')}
          />
          <Show when={page() === 'transfer'}>
            <TransferPage
              onEmulator={() => setPage('run')}
              onFlash={() => {
                setFirmwareTab('flash');
                setPage('firmware');
              }}
              pages={{ has: (id) => modulePages().some((item) => item.id === id), open: openModule }}
            />
          </Show>
          <Show when={page() === 'files' && !app.target.switching() && selected()} keyed>
            {(ops) => (
              <FilesPage
                store={ops.store}
                refresh={cardRefresh}
                halted={() =>
                  target().kind === 'emulator' && paused()
                    ? 'The emulator is paused. Press Run to read its card.'
                    : null
                }
                save={(name, bytes) => props.host.fs.saveLog(bytes, name, 'file')}
                extra={
                  <Show when={target().kind === 'emulator'}>
                    <CardPanel host={props.host} reload={reset} logWriter={logWriter} />
                  </Show>
                }
              />
            )}
          </Show>
          <Show when={page() === 'firmware'}>
            <div class="firmware-workspace">
              <Show when={props.host.symbols?.catalogFrame}>
                <div class="firmware-tabs">
                  <Segmented
                    label="Firmware view"
                    options={
                      [
                        { id: 'flash', label: 'Flash' },
                        { id: 'catalog', label: 'Catalog' },
                      ] as const
                    }
                    value={firmwareTab()}
                    onChange={setFirmwareTab}
                  />
                </div>
              </Show>
              <Show when={firmwareTab() === 'catalog' && props.host.symbols?.catalogFrame} fallback={<FirmwarePage />}>
                <FirmwareCatalog
                  symbols={props.host.symbols!}
                  selection={catalogSelection()}
                  source={symbolSource()}
                  imageRevision={isEmulator() ? info() : connectionState()}
                  imageFor={(source) => selectedSymbolImage(props.host, source)}
                  select={setCatalogSelection}
                  settings={() => setPage('settings')}
                  back={fromProfile() ? () => setPage('run') : undefined}
                />
              </Show>
            </div>
          </Show>
          <main class="appearance-page" hidden={page() !== 'settings'} aria-label="Settings">
            <section>
              <h2>Settings</h2>
              <h3>Appearance</h3>
              <label>
                Theme
                <select
                  value={props.appearance.theme()}
                  onChange={(event) => props.appearance.selectTheme(event.currentTarget.value)}
                >
                  <For each={Object.entries(themes)}>{([id, label]) => <option value={id}>{label}</option>}</For>
                </select>
              </label>
              <label>
                Palette
                <select
                  value={props.appearance.palette()}
                  onChange={(event) => props.appearance.selectPalette(event.currentTarget.value)}
                >
                  <For each={Object.entries(palettes)}>{([id, label]) => <option value={id}>{label}</option>}</For>
                </select>
              </label>
            </section>
            <section aria-label="Startup">
              <h3>Startup</h3>
              <label>
                <span>Open last firmware at start</span>
                <input
                  type="checkbox"
                  checked={firmware.loadOnStart()}
                  onChange={(event) => firmware.chooseLoadOnStart(event.currentTarget.checked)}
                />
              </label>
            </section>
            <section id="settings-new-workspaces" aria-label="New workspaces">
              <h3>New workspaces</h3>
              <label>
                <span>Restore checkpoint</span>
                <input
                  type="checkbox"
                  checked={firmware.defaultRestore()}
                  onChange={(event) => firmware.chooseDefaultRestore(event.currentTarget.checked)}
                />
              </label>
              <DefaultModules device={device()} note="Modules to install on a new workspace card." />
            </section>
            <LayoutSettings
              platform={platform}
              panes={{ sidebar: sidebarOpen(), instruments: dock.open(), inspector: dock.inspectorOpen() }}
              toggle={(id) => commands[id]()}
              use={commands['use-layout-default']}
              reset={commands['reset-layout']}
            />
            <KeyboardShortcuts platform={platform} />
            <ImportedFolderSetting host={props.host} />
            <Show when={props.host.symbols} keyed>
              {(symbols) => (
                <FirmwareSymbols
                  shown={page() === 'settings'}
                  symbols={symbols}
                  source={symbolSource()}
                  imageRevision={isEmulator() ? info() : connectionState()}
                  imageFor={(binding) => selectedSymbolImage(props.host, binding)}
                  targetName={targetLabel(target())}
                  openCatalog={props.host.symbols?.catalogFrame ? (sha256) => openCatalog({ sha256 }) : undefined}
                />
              )}
            </Show>
          </main>
        </div>
        <Show when={!app.target.switching() && selected()} keyed>
          {(source) => (
            <SidePanels
              dock={dock}
              host={props.host}
              visible={workspacePage()}
              liveDsp={performanceOpen() && performanceView() === 'DSP blocks' && !savedPerformance.current()}
              savedCapture={savedPerformance.current()}
              showCaptureControls={showCaptureControls}
              openCapture={() => captureInput?.click()}
              captureContext={workspace?.captureContext}
              collectSpans={performanceOpen() && source.target.kind !== 'none'}
              profileGeneration={isEmulator() ? emulatorGeneration() : 1}
              onSpanRecording={setSpanRecording}
              openCatalog={
                props.host.symbols?.catalogFrame
                  ? (path, sha256, entry) => openCatalog({ path, sha256, entry })
                  : undefined
              }
              active={!isEmulator() || !!status()}
              source={source}
            />
          )}
        </Show>
      </div>

      <InstrumentDock
        dock={dock}
        visible={workspacePage()}
        available={(instrument) => (instrument === 'Scope' || instrument === 'Spectrum' ? !!analyzerFeed : true)}
        onDragging={setDockDrag}
        render={(instrument) => (
          <Switch>
            <Match when={instrument === 'Log'}>
              <div class="log-drawer log-body">
                <LogPanel
                  host={props.host}
                  follow={logFollow}
                  log={log}
                  close={() => dock.hide('Log')}
                  emulatorRunning={props.logSources?.emulator.running ?? (() => !!status())}
                  devicePort={props.logSources?.device.port ?? lastMidiPort}
                  toggleKey={logKey}
                />
              </div>
            </Match>
            <Match when={instrument === 'Performance'}>
              <Suspense fallback={<p role="status">Opening performance history…</p>}>
                <PerformancePanel
                  points={utilization().points()}
                  now={now()}
                  estimated={isEmulator()}
                  view={performanceView()}
                  setView={setPerformanceView}
                  showProfile={showProfile}
                  recording={spanRecording()}
                  savedPerformance={savedPerformance}
                  activeTarget={selected().target.kind !== 'none' && (!isEmulator() || !!status())}
                  metrics={readings()}
                />
              </Suspense>
            </Match>
            <Match when={analyzerFeed}>
              {(feed) => (
                <Suspense fallback={<p role="status">Opening analyzer…</p>}>
                  <AnalyzerPanel
                    feed={feed()}
                    mode={instrument === 'Spectrum' ? 'Spectrum' : 'Scope'}
                    target={selected().target}
                  />
                </Suspense>
              )}
            </Match>
          </Switch>
        )}
      />

      <StatusBar
        isEmulator={isEmulator()}
        inactive={isEmulator() ? paused() || !status() || !!booting() : connection().state !== 'connected'}
        label={statusLabel()}
        remoteAudio={<Show when={remoteAudio}>{(audio) => <RemoteAudio audio={audio()} source={selected} />}</Show>}
        outputDevice={audio()?.output_device}
        dspOff={isEmulator() && !!status() && dspHere() && info()?.dsp?.enabled === false}
        rate={rate()}
        buildInfo={buildInfo()}
        underrunRate={underrunsPerMinute()}
        load={load_()}
        remoteHealth={remoteHealth()}
        currentJob={currentJob()}
        jobCount={jobs().list.length}
        reloadNote={reloadNote()}
        unreadErrors={log.unread()}
        onShowPerformance={showPerformance}
        onShowLog={() => showInDock('Log')}
      />
    </div>
  );
}
