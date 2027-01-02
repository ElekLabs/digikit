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
  Match,
  Show,
  Switch,
  Suspense,
  createEffect,
  createMemo,
  createSignal,
  onCleanup,
  onMount,
  untrack,
} from 'solid-js';
import { emulatedClock, identifyDevice, RuntimeEvents, type EmuStatus } from '@digi/dk-session';
import ModulePageView from '@digi/workbench-core/ui/module-ui/ModulePageView.tsx';
import { hasModuleEntry } from '@digi/workbench-core/module-ui/module-page-tabs.ts';
import { moduleFilePage, moduleFilePages } from './modules/module-file-pages';
import { runtimeModulePages } from './modules/runtime-module-pages';
import { pace } from './session/target/pace';
import { modulePageLoaders } from './modules/module-page-loaders';
import { createDeviceChannelFactory } from '@digi/workbench-core/module-ui/device-channel-factory.ts';
import type { ModuleChannelFactory } from '@digi/workbench-core/module-ui/module-channel-factory.ts';
import {
  createModulePageRegistry,
  type ModulePageLoaders,
} from '@digi/workbench-core/module-ui/module-page-registry.ts';
import LivePanel, { type LivePanelApi } from '@digi/workbench-core/ui/components/LivePanel.tsx';
import { defaultFaceplate, panelOf, panels } from '@digi/workbench-core/data/faceplates.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { NativeAudioStatus } from '@digi/workbench-core/runtime/runtime.ts';
import { bootingStatus } from './startup/boot-core';
import { createBootMonitor } from './startup/boot-monitor';
import { bumpCardRefresh, cardRefresh } from './card/card-state';
import CardPanel from './card/CardPanel';
import WorkspaceMenu, { type WorkspaceMenuApi } from './workspace/WorkspaceMenu';
import WorkspaceDraftDialog from './workspace/WorkspaceDraftDialog';
import Notices from './notices/Notice';
import { createNotices } from './notices/notices';
import { holdReload } from './startup/held-reload';
import { createStatusMessage, realClock } from './shell/status-message';
import { editionFailureText } from '@digi/workbench-core/edition/host-edition.ts';
import { cardRows, compileStaleModules, updateStaleModules } from '@digi/workbench-core/transfer/stale-update.ts';
import { eventText, hasLogLine, type TransferEvent } from '@digi/workbench-core/transfer/transfer-core.ts';
import { logTransferEvent } from '@digi/workbench-core/transfer/event-log.ts';
import { detectPlatform } from '@digi/workbench-core/platform.ts';
import { firmwareReady, modulesLoaded } from './emulator/modules-loaded';
import { bootFailures } from '@digi/workbench-core/modules/stale-modules.ts';
import { createCardPrepare } from './firmware/card-prepare';
import { createWorkspaceSession } from './session/session';
import { createWorkspaces } from './workspace/workspaces';
import { createWorkspaceConfirm } from './workspace/workspace-confirm';
import type { LeaveChoice } from './workspace/workspace-decisions';
import type { SlowChoice } from './session/queue';
import WorkspaceConfirm from './workspace/WorkspaceConfirm';
import { connectionView } from '@digi/workbench-core/transfer/connection-core.ts';
import { targetLabel } from '@digi/workbench-core/transfer/target.ts';
import { createTargetHealth } from './target/target-health';
import type { SpanRecording } from './profile/span-recording';
import type { PerformanceView } from './profile/PerformancePanel';
import { createSavedPerformance } from './profile/saved-performance';
import Reading from './profile/Reading';
import { createUtilizationHistory, type UtilizationPoint } from './profile/utilization-history';
import { percent } from './target/device-health';
import type { Page } from './page-core';
import ScreenFocusView from '@digi/workbench-core/ui/screen/ScreenFocusView.tsx';
import { createScreenFocus } from '@digi/workbench-core/ui/screen/screen-focus.ts';
import { createScreenFrame } from '@digi/workbench-core/ui/screen/screen-frame.ts';
import { markStartup, startupLine, startupMarks } from './startup/startup-timing';
import { healthChanges, healthStart } from './log/log-core';
import { createEmulatorControls } from './emulator/controls';
import { createWorkbenchEmulator } from './emulator/emulator';
import type { Appearance } from './appearance';
import SettingsPage from './settings/SettingsPage';
import { syncAppIcon } from './app-icon';
import { createLogFollow, followSession, type FollowEnv } from './log/log-follow';
import { createDkProfLoader } from './dkprof-env';
import { createActiveCalibrations } from '@digi/workbench-core/profile/calibration-active.ts';
import { createDeviceNames, createEmulatorNames, selectedSymbolImage } from './log/log-names-backend';
import { ProfilerLoan } from '@digi/workbench-core/live/profiler-loan.ts';
import { installDebugModule } from './live/install-debug';
import { createWorkbenchLiveRun } from './live/live-run-backend';
import { emulatorFollowable, windowShown } from './log/log-follow-core';
import type { DesktopApps } from './desktop-app';
import InstrumentDock from './layout/InstrumentDock';
import FailureDrawer from './dsp-page/FailureDrawer';
import { createBaseline } from './dsp-page/baseline/baseline';
import { planRun } from './dsp-page/baseline/planner';
import { deferredView } from './layout/deferred-view';
import { PAGE_MIN_PX } from './layout/dock-core';
import { createAnalyzerFeed } from './analyzer/analyzer-feed';
import { bindWorkspaceLayout } from './workspace/workspace-layout';
import { createWorkspaceDocument } from './workspace/workspace-document';
import { createCommands } from './commands/create-commands';
import { createPauseControl } from './emulator/pause-control';
import { underrunRate, type UnderrunReading } from './profile/underrun-rate';
import type { Instrument } from './layout/dock-layout';
import DspPage from './dsp-page/DspPage';
import RecordingStatus from './dsp-page/recording/RecordingStatus';
import type { ProjectTarget } from './dsp-page/recording/left-project';
import type { RecordingTarget } from './dsp-page/recording/recording-target';
import LogPanel from './log/LogPanel';
import { AddressLinksContext, type AddressLinks } from './address/address-links';
import { createFunctionLocator } from './address/function-locator';
import { createReturnPoint } from './shell/return-point';
import MidiPanel from './midi/MidiPanel';
import { createMidiInstrument } from './midi/midi-instrument';
import { createTargetMidi } from '@digi/workbench-core/transfer/target-midi.ts';
import ExplorePage, { catalogUnavailable, exploreUnavailable, type ExploreRequest } from './explore/ExplorePage';
import type { Host } from '@digi/workbench-core/host/host.ts';
import SidePanels from './layout/SidePanels';
import { stageFiles } from './profile/stage-files';
import { createTargetCaptures, type TargetCaptures } from '@digi/workbench-core/profile/target-captures.ts';
import TitleBar from './TitleBar';
import RemotePage from './remote/RemotePage';
import RemoteAudio from './remote/RemoteAudio';
import { createRemoteAudio } from './remote/audio';
import type { WorkerFactory } from '@digi/workbench-core/workers.ts';
import { useFirmwareApp, useTransferApp } from '@digi/workbench-core/transfer/app-context.ts';
import { audioProcessorLabel, dspLine } from './dsp/dsp-core';
import { running as flashRunning } from '@digi/workbench-core/firmware/firmware-core.ts';
import RunControls from './emulator/RunControls';
import { createPrefs } from './prefs';
import KeyHints from './commands/KeyHints';
import { createKeyHintsOwner } from './commands/key-hints-owner';
import { bindQuit } from './workspace/workspace-quit';
import { holds } from './session/holds';
import { bindAppLog } from './log/app-log';
import Navigation from './shell/Navigation';
import MeasuringStatus from './live/MeasuringStatus';
import StatusBar from './shell/StatusBar';
import { isStopped } from './target/target-menu-items';
import StartEmulatorButton from './emulator/StartEmulatorButton';
import TransferPage from '@digi/workbench-core/ui/transfer/TransferPage.tsx';
import FirmwarePage from '@digi/workbench-core/ui/firmware/FirmwarePage.tsx';
import { targetOps } from '@digi/workbench-core/target-ops/session-store.ts';
import FilesPage from '@digi/workbench-core/ui/files/FilesPage.tsx';
import { errorText } from '@digi/error-text';

export interface WorkbenchShellOptions {
  /** The channel of a loaded module instance. The default is the device's; the preview simulates one. */
  moduleChannels?: ModuleChannelFactory;
  /** The module pages to load. The default is the pages of the modules in this checkout; the preview adds the fixtures'. */
  modulePageLoaders?: ModulePageLoaders;
  initialPage?: Page;
  /** The preview served to a browser: its simulated emulator has no reload of its own, so the browser's reload stays outside the emulator page. */
  browserPreview?: boolean;
  logSources?: Pick<FollowEnv, 'emulator' | 'device'>;
  initialDockHeight?: number;
  /** The preview only: utilization samples the emulator history starts with (a minute of readings without the wait). */
  utilizationSeed?: (now: number) => UtilizationPoint[];
  /** The preview only: captures of the sound chip that the app starts with. */
  targetCaptures?: TargetCaptures;
  /** The host could not name its edition: the app runs as the user edition and says so in an error notice. */
  editionFailure?: Error;
}

export default function WorkbenchShell(
  props: WorkbenchShellOptions & {
    appearance: Appearance;
    host: Host;
    analyzerWorkers: WorkerFactory<'analyzer'>;
    tools: Pick<DesktopApps, 'layout' | 'log' | 'logWriter' | 'emulatorActions' | 'speaker' | 'recording'>;
  },
) {
  const app = useTransferApp();
  syncAppIcon({
    host: props.host,
    root: document.documentElement,
    theme: props.appearance.theme,
    palette: props.appearance.palette,
    log: props.tools.logWriter,
  });
  onCleanup(app.connection.dispose);
  const fw = useFirmwareApp();
  const { layout, log, logWriter, emulatorActions, speaker, recording } = untrack(() => props.tools);
  const { logEvent, logInput } = logWriter;
  const notices = createNotices({
    log: (level, text, detail) => logEvent('app', level, text, detail),
    showLog: () => showInDock('Log'),
  });
  const editionFailure = untrack(() => props.editionFailure);
  if (editionFailure) notices.post({ tone: 'error', text: editionFailureText(editionFailure) });
  // development only: a production build has no `import.meta.hot`
  if (import.meta.hot) {
    const reload = holdReload((event, listener) => import.meta.hot!.on(event, listener));
    createEffect(() => {
      if (reload.held())
        notices.post({
          key: 'code-changed',
          tone: 'info',
          text: 'App code changed',
          sticky: true,
          actions: [{ label: 'Reload', run: reload.reload }],
        });
    });
  }
  /** A failure to tell the user: a notice, which writes the Log line unless a job or the executor wrote it (`cause`). */
  const reportError = (cause: unknown) => notices.post({ tone: 'error', text: errorText(cause) }, cause);
  /** The emulator's own error line: it replaces the one before, and '' ends it. */
  const setFirmwareError = (text: string, cause?: unknown) =>
    text ? notices.post({ key: 'firmware', tone: 'error', text }, cause) : notices.clear('firmware');
  const savedPerformance = createSavedPerformance();
  const targetCaptures = untrack(() => props.targetCaptures) ?? createTargetCaptures();
  // the dock's views with code of their own: the shell holds each load, for the dock moves a view from side to side while it loads
  const PerformancePanel = deferredView(() => import('./profile/PerformancePanel'), 'Opening performance history…');
  const AnalyzerPanel = deferredView(() => import('./analyzer/AnalyzerPanel'), 'Opening analyzer…');
  // the preview starts with a dock of this height
  if (props.initialDockHeight) layout.setHeight(props.initialDockHeight);
  const { emulatorSession, lastMidiPort, lastMidiSession, target } = app.target;
  const { busy, currentJob, jobs, starting, syncControllerJob } = app.jobs;
  const flashRun = fw.state.run;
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
  const statusMessage = createStatusMessage(realClock);
  onCleanup(statusMessage.dispose);
  const [now, setNow] = createSignal(Date.now());
  const [load_, setLoad] = createSignal<NativeAudioStatus['load']>();
  const [audio, setAudio] = createSignal<NativeAudioStatus>();
  const [rate, setRate] = createSignal<number>();
  const [underrunsPerMinute, setUnderrunsPerMinute] = createSignal<number>();
  const [dockDrag, setDockDrag] = createSignal(false);
  const [page, setPage] = createSignal<Page>(props.initialPage ?? 'run');
  const [moduleId, setModuleId] = createSignal('');
  const [exploreRequest, setExploreRequest] = createSignal<ExploreRequest>();
  const filePages = moduleFilePages(app);
  const runtimePage = runtimeModulePages(
    app,
    props.moduleChannels ?? createDeviceChannelFactory(app, (files) => props.host.fs.saveFiles(files)),
    createModulePageRegistry(props.modulePageLoaders ?? modulePageLoaders, (text, detail) =>
      logEvent('app', 'warn', text, detail),
    ),
    (id, schema, definition, channel, imported) => moduleFilePage(app, id, { schema, channel, definition, imported }),
    app.env.library.importedPage?.bind(app.env.library),
  );
  const modulePages = createMemo(() => {
    if (app.target.switching() || app.target.libraryOnly()) return [];
    return app.inventory.modules().flatMap((module) => {
      const { name } = module;
      const view = runtimePage(module) ?? filePages.get(name);
      return view && hasModuleEntry(view.descriptor)
        ? [{ id: name, name: view.descriptor.name, icon: view.descriptor.icon, view }]
        : [];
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
  /** The modules of the emulator's boot, answered when its boot report has none still loading. */
  const emulatorModulesLoaded = async () => modulesLoaded(await emulatorSession());
  /** The emulator's firmware is ready (FW_READY in the debug log): the health the clean stop asks for. */
  const emulatorFirmwareReady = async () => {
    const session = await emulatorSession();
    return firmwareReady(session, new RuntimeEvents(session, session.clock));
  };
  /** The load codes of the emulator's boot now, for a boot that is not waited for (a resume). */
  const emulatorLoadStates = async () => (await emulatorSession()).loadStates();
  let live: LivePanelApi | undefined;
  const screenFrame = createScreenFrame();
  let lastAudio: { produced: number; wall: number } | undefined;
  let underruns: UnderrunReading[] = [];
  let health = healthStart();

  /** Log a guest fault, stall or DSP halt when it starts (the app polls the status; it gets no events from the controller). */
  const watchHealth = (reading: Parameters<typeof healthChanges>[1]) => {
    const seen = healthChanges(health, reading);
    health = seen.health;
    seen.entries.forEach(logInput);
  };

  const {
    runtime,
    outsideApp,
    buildInfo,
    signal,
    firmware,
    start: startEmulator,
  } = createWorkbenchEmulator({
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
    installer: fw.defaults.installer,
    ticked: fw.defaults.tickedFor,
    updateCardFiles: async (pkg, stop, line) => {
      const onEvent = (e: TransferEvent) => {
        if (hasLogLine(e)) logTransferEvent(app, e, line);
      };
      return app.backend.updateCardFiles(pkg, onEvent, 'emulator', line, stop);
    },
    logWriter,
    showSnapshot: (snapshot) => live?.show(snapshot),
    releaseHeldKeys: () => live?.releaseAll(),
    setError: setFirmwareError,
    message: statusMessage,
    notices,
    watchSnapshotError: (error) => watchHealth({ error }),
    resetHealth: () => (health = healthStart()),
    setBrowseDevice: app.state.setBrowseDevice,
    clearInventory: app.inventory.clear,
    bumpCardRefresh,
  });

  const { status, emulatorLoaded, paused, booting, knownDevice, info, emulatorGeneration, dspHere } = firmware;

  // a memo: `status` is set once per display frame, and the panels must hear of a change of this value only
  const sidePanelsShown = createMemo(() => page() === 'run');
  // the inspector belongs to the workspace pages: the device and the DSP checks; the dock sits under every page
  const workspacePage = createMemo(() => page() === 'run' || page() === 'dsp');
  const logOpen = () => layout.shows('Log');
  const performanceOpen = () => layout.shows('Performance');
  // the Log on screen: what arrives is seen
  createEffect(() => logOpen() && log.markSeen());
  const selected = createMemo(() =>
    targetOps(app.target, {
      pause: async () => firmware.pause(),
      resume: async () => firmware.resume(),
      reset: () => controls.reset(),
      hold: () => {
        if (starting() !== undefined || booting()) return { kind: 'starting' };
        if (!emulatorLoaded()) return { kind: 'stopped' };
        return paused() ? { kind: 'paused' } : undefined;
      },
    }),
  );
  const isEmulator = () => selected().target.kind === 'emulator';
  // the way back leads to what one target showed since one start of it
  const originSubject = createMemo(() => ({
    target: selected(),
    start: isEmulator() ? emulatorGeneration() : undefined,
  }));
  const returnPoint = createReturnPoint({ page, setPage, subject: originSubject });
  /** `from` is the link or control that asked, for the way back; without it there is none. */
  function openExplore(request: ExploreRequest, from?: HTMLElement) {
    returnPoint.follow(from, 'explore');
    setExploreRequest(request);
    setPage('explore');
  }
  /** The flash is its own page: nothing to go back to from there. */
  function openFlash() {
    returnPoint.follow(undefined, 'firmware');
    setPage('firmware');
  }
  const hostSymbols = untrack(() => props.host.symbols);
  const functionLocator = createFunctionLocator({
    locate: hostSymbols?.explore?.locate,
    revision: hostSymbols?.revision,
  });
  // what runs now in the emulator; nothing is measured until a view starts it
  const profiler = new ProfilerLoan();
  const liveRun = createWorkbenchLiveRun({
    host: untrack(() => props.host),
    profiler,
    locator: functionLocator,
    target: selected,
    emulatorStart: () => (emulatorLoaded() ? emulatorGeneration() : undefined),
    prof: () => dkprof(),
  });
  createEffect(() => {
    selected();
    emulatorGeneration();
    emulatorLoaded();
    void liveRun.subjectChanged();
  });
  onCleanup(untrack(() => fw.env.onPageLeave)({ left: () => void liveRun.stop() }));
  onCleanup(() => void liveRun.stop());
  const installDebug = () => void installDebugModule(app, () => untrack(selected).check());
  const addressLinks: AddressLinks = {
    resolve: functionLocator.resolve,
    openFunction: ({ release, function: found }, from) =>
      openExplore({ view: 'function', sha256: release, cpu: found.cpu, entry: found.entry }, from),
  };
  // one capture stream and worker for the Scope and the Spectrum; it runs only while a pane shows one of them
  const analyzerFeed =
    props.host.analyzer &&
    createAnalyzerFeed({
      host: props.host.analyzer,
      workers: props.analyzerWorkers,
      target: () => selected().target,
      active: () => layout.shows('Scope') || layout.shows('Spectrum'),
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
    release: (source) => selectedSymbolImage(props.host, source),
    push: logWriter.logInputs,
    // the card's rows only add the files' runtime versions: without them the line has none
    failures: async (states) => bootFailures(states, await cardRows(app.backend).catch(() => [])),
    shown: windowShown,
  });
  // when the selected target takes MIDI: the MIDI Controller plays through it, and an audition holds it while it records
  const targetMidi = createTargetMidi({
    target: app.target,
    jobs: app.jobs,
    connection: app.connection,
    hold: () => selected().run.hold?.(),
    onPageLeave: untrack(() => fw.env.onPageLeave),
  });
  const quiet = () => targetMidi.claim('The audition');
  const remoteAudio = untrack(() =>
    props.host.ports.audio ? createRemoteAudio(props.host.ports.audio, () => app.env.targets.ports()) : undefined,
  );
  const recordingTarget = createMemo<RecordingTarget | string | undefined>(() => {
    const warning = safeBootWarning();
    if (warning) return warning;
    const capture = props.host.dspCapture;
    if (!capture) return;
    if (app.target.switching() || targetBusy()) return 'Wait for the selected target to connect.';
    const binding = selected();
    if (binding.target.kind === 'none' || app.target.libraryOnly()) return 'Select an emulator or MIDI target.';
    /** What a device and the emulator give a recording through the same code. */
    const shared = {
      capture,
      saveWav: (bytes: Uint8Array, name: string) => props.host.fs.saveLog(bytes, name, 'file'),
      listScenarios: props.host.dspQuality?.listTargetScenarios,
      checkTakes: props.host.dspQuality?.checkTakes,
      // the library's view and install of the selected target: the modules that a target test needs on it
      provision: {
        rows: async () => (await app.backend.list()).modules,
        install: (ids: string[]) => app.backend.install(ids, () => {}),
        addToBootSelection: (paths: string[]) => app.backend.addToBootSelection(paths, () => {}),
      },
      quiet,
    };
    if (binding.target.kind === 'midi') {
      if (!remoteAudio) return 'USB audio capture is unavailable.';
      return {
        ...shared,
        binding,
        publishRun: props.host.dspQuality?.targetFixture,
        openRunFolder: (run) => props.host.shell.openRunFolder(run),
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
      ...shared,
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
      source: { kind: 'emulator', session },
      playbackClock: (signal) =>
        emulatedClock(async () => {
          signal.throwIfAborted();
          check();
          return props.host.rpc.call<EmuStatus>('status', {}, session);
        }),
    };
  });
  // What a restore of the user's project needs of the selected target: no audio, so it is there when a recording is not.
  const projectTarget = createMemo<ProjectTarget | undefined>(() => {
    if (app.target.switching() || targetBusy() || app.target.libraryOnly()) return;
    const binding = selected();
    if (binding.target.kind === 'none') return;
    if (binding.target.kind === 'emulator') {
      emulatorGeneration();
      if (!emulatorLoaded() || paused() || emulatorBusy()) return;
    }
    return { binding, quiet };
  });
  createEffect(() => {
    const held = projectTarget();
    untrack(() => recording.project.watch(held));
  });
  // a project that the user loads on the device takes the notice away
  const leftProjectCheck = window.setInterval(
    () => recording.project.record() && void recording.project.check(),
    10_000,
  );
  onCleanup(() => window.clearInterval(leftProjectCheck));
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
  const panel = () => panelOf(device());
  const audioProcessor = () =>
    audioProcessorLabel(registry.ids.includes(device()) ? registry.get(device()) : undefined);
  const inventoryConnected = createMemo(() => connectionState() === 'connected');
  // Keep loaded modules available to the shell while Transfer is closed. Transfer's own
  // read publishes to the same inventory when it is open.
  createEffect(() => {
    const current = target();
    cardRefresh();
    inventoryConnected();
    app.changes.count();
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
    void app.backend.refreshInventory();
  });
  onCleanup(app.changes.watch());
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

  const [performanceView, setPerformanceView] = createSignal<PerformanceView>('Utilization');
  const [spanRecording, setSpanRecording] = createSignal<SpanRecording>();
  // an instrument is asked for from any page: the dock shows it and the page stays
  const showInDock = (instrument: Instrument) => layout.show(instrument);
  const showPerformance = (view: PerformanceView) => {
    setPerformanceView(view);
    showInDock('Performance');
  };
  const showCaptureControls = (view?: PerformanceView) => showPerformance(view ?? performanceView());
  const showProfile = () => {
    setPage('run');
    layout.setInspectorTab('profile');
    layout.setInspectorOpen(true);
  };
  let captureInput: HTMLInputElement | undefined;
  const openCapture = async (file: Pick<File, 'name' | 'text'>) => {
    const capture = await savedPerformance.open(file);
    if (!capture || capture !== savedPerformance.current()) return;
    showProfile();
    showCaptureControls(capture.dsp ? 'DSP blocks' : capture.trace ? 'Timeline' : 'Spans');
  };
  const workspaceHost = untrack(() => props.host.workspaces);
  // the open workspace's document is shared with the layout owner, which follows its id
  const workspaceDocument = createWorkspaceDocument();
  const workspaceLayout = bindWorkspaceLayout({
    storage: app.storage,
    layout,
    id: () => workspaceDocument.current()?.id,
  });
  // the MIDI Controller plays the selected target, and lives here so that a chosen input stays forwarded while another view shows
  const baselinePort = untrack(() => props.host.dspQuality?.baseline);
  const baseline =
    baselinePort &&
    createBaseline(
      baselinePort,
      () => ({ theme: props.appearance.theme(), palette: props.appearance.palette() }),
      planRun,
    );
  const midi = createMidiInstrument({
    host: untrack(() => props.host),
    storage: app.storage,
    workspaceId: () => workspaceDocument.current()?.id,
    target: targetMidi,
  });
  const workspaceConfirm = createWorkspaceConfirm();
  const workspaces = workspaceHost && createWorkspaces({ storage: app.storage, host: workspaceHost });
  const workspace =
    workspaceHost &&
    workspaces &&
    createWorkspaceSession({
      // Save As: the copy keeps the dock and the MIDI Controller's settings
      layout: {
        adopt(from, to) {
          workspaceLayout.adopt(from, to);
          midi.settings.adopt(from, to);
        },
      },
      document: workspaceDocument,
      host: workspaceHost,
      pickFirmware: (start) => props.host.emu.pickSyx(start),
      firmware,
      jobs: app.jobs,
      logJob: app.env.logJob,
      notices,
      runtimeReport: safeBootWarning,
      announce: statusMessage.confirm,
      workspaces,
      hardware: {
        cancelPending: app.target.cancelPending,
        read: async () => {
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
      runtime: {
        session: emulatorSession,
        modulesLoaded: emulatorModulesLoaded,
        firmwareReady: emulatorFirmwareReady,
        loadStates: emulatorLoadStates,
        debug: (text, detail) => logEvent('app', 'debug', text, detail),
      },
      native: {
        status: async () => runtime()?.controllerStatus?.(),
        cancel: async () => runtime()?.cancelJob?.(),
        join: async () => runtime()?.join?.(),
        next: (signal) => pace(500, signal),
      },
      target: {
        current: app.target.target,
        device: () => {
          const state = app.connection.connection();
          return state.state === 'connected' ? state.device.id : undefined;
        },
      },
      confirm: workspaceConfirm.ask,
      decide: (prompt, signal) =>
        workspaceConfirm.choose<LeaveChoice>(
          prompt.message,
          [
            { label: prompt.save, value: 'save' },
            { label: prompt.discard, value: 'discard' },
          ],
          'cancel',
          signal,
          prompt.stay,
        ),
      slow: (prompt) =>
        workspaceConfirm.choose<SlowChoice>(
          prompt.message,
          [
            { label: prompt.leave, value: 'leave' },
            { label: prompt.wait, value: 'wait' },
          ],
          'cancel',
        ),
      prepareCard: createCardPrepare({
        firmware: untrack(() => props.host.firmware),
        library: untrack(() => props.host.library),
        workspace: workspaceHost,
        installer: fw.defaults.installer,
        systemPackage: fw.env.systemPackage,
        transfer: () => app,
        log: (text, detail) => logEvent('app', 'warn', text, detail),
      }),
      cardModules: {
        rows: () => cardRows(app.backend),
        compilerReady: () => app.env.assets.groups().compiler.state === 'ready',
        compile: (on, ids, stop) => compileStaleModules(app.loadCompiled, on, ids, stop),
        update: (_device, ids, line) =>
          updateStaleModules(
            app.backend,
            ids,
            (e) => {
              if (hasLogLine(e)) line(eventText(e));
            },
            line,
          ),
      },
      // not while the target switches: the workspace's card and target are settling
      holds: () =>
        holds({
          switching: app.target.switching,
          jobs: app.jobs,
          recording: () => !!spanRecording()?.running(),
          selected: () => (app.target.target().kind === 'midi' ? 'device' : 'emulator'),
        }),
      clearCapture: savedPerformance.returnToLive,
    });
  // a stopped emulator has no picture: the faceplate drops the last frame and its LEDs
  createEffect(() => {
    if (workspace && isStopped(workspace.emulatorLifecycle(), workspace.emulatorCardHeld())) live?.clear();
  });
  // the ticks, Reset, the file watcher and the app's start act on the workspace; the native session starts once it exists
  const controls = createEmulatorControls({
    firmware,
    workspace,
    signal,
    busy: app.jobs.busy,
    report: reportError,
  });
  onCleanup(emulatorActions.registerReloadWithRuntime(controls.reloadWithRuntime));
  onMount(() => void startEmulator({ applyLaunch: controls.applyLaunch, pollSource: controls.pollSource }));
  const platform = detectPlatform();
  let workspaceMenu: WorkspaceMenuApi | undefined;
  // a modal question (the draft dialog, the confirm) is open: the native workspace actions wait behind it
  const modalOpen = () => !!workspace?.draft() || !!workspaceConfirm.question();
  // the emulator is starting: the controller's boot job, the firmware's load, or the workspace's card before either shows (one fact for the panels)
  const emulatorStarting = () => starting() !== undefined || !!booting() || !!workspace?.starting();
  // the Workspace menu shows for every target on every page; it waits while the target switches
  const workspaceMenuVisible = () => !app.target.switching();
  bindAppLog({ host: props.host, writer: logWriter, report: reportError });
  if (workspace && workspaceHost)
    bindQuit({ host: workspaceHost, decide: workspace.quit, leaving: targetMidi.leave, report: reportError });
  // The Settings page, scrolled to a section: Default Modules… in the Modules menu, the PGO warning of the status bar
  const showSettings = (section: string) => {
    setPage('settings');
    requestAnimationFrame(() =>
      document.getElementById(section)?.scrollIntoView({ block: 'start', behavior: 'smooth' }),
    );
  };
  // The panel toggles of the title bar.
  const { readPref, writePref } = createPrefs(untrack(() => app.storage));
  const keyHints = createKeyHintsOwner({ platform, readPref, writePref });
  onMount(() => onCleanup(keyHints.listen()));
  // The commands of the workbench (commands/): the native menu, the menus, the buttons and the keys run and read through the router.
  const { router, onKey: runKey } = createCommands({
    platform,
    layout,
    workspace,
    nativeMenuHost: untrack(() => props.host.emu.inApp()) ? workspaceHost : undefined,
    browserPreview: !!props.browserPreview,
    emulatorPage: () => page() === 'run' && isEmulator(),
    pause: createPauseControl({
      firmware,
      run: () => selected().run,
      switching: app.target.switching,
      busy: app.jobs.busy,
      report: reportError,
    }),
    openRename: () => workspaceMenu?.rename(),
    blocked: () => modalOpen() || aboutOpen(),
    say: statusMessage.confirm,
    report: reportError,
  });
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape' && screenFocus.focused()) screenFocus.exit();
    else runKey(e);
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

  const saveDiagnostics = async () => {
    try {
      const r = runtime();
      const report = await r?.diagnostics();
      if (!r?.saveDiagnostics || !report) return;
      const path = await r.saveDiagnostics(
        `digiemu-${report.device}-diagnostics.json`,
        JSON.stringify(report, null, 2),
      );
      statusMessage.confirm(`Diagnostics saved to ${path}.`);
      logEvent('emulator', 'info', `diagnostics saved to ${path}`);
    } catch (e) {
      notices.post({ tone: 'error', text: `Diagnostics failed. ${errorText(e)}` });
    }
  };
  // `?about=1` opens About at startup (previews and screenshots); `?about-still=t,wave` freezes its scene.
  const [aboutOpen, setAboutOpen] = createSignal(aboutPreview(location.search).open);
  const openRepository = async () => {
    try {
      await props.host.shell.openRepository();
    } catch (e) {
      notices.post({ tone: 'error', text: `Repository open failed. ${errorText(e)}` });
    }
  };
  // the runtime logs of the emulator and of the device on the MIDI port chosen last (nothing is read while the emulator is paused)
  const dkprof = createDkProfLoader(props.host);
  // one for the Calibration tab, the Profile tab and the signal path of Explore
  const calibrations = createActiveCalibrations(app.storage);
  const logFollow = createLogFollow({
    follow: log.followOn,
    push: logWriter.logInputs,
    flashing: () => flashRunning(flashRun()),
    shown: windowShown,
    drawerOpen: logOpen,
    emulator: props.logSources?.emulator ?? {
      running: () => emulatorFollowable(status(), paused(), !!booting() || starting() !== undefined),
      session: async () => followSession(await emulatorSession()),
      makeNames: () => createEmulatorNames(props.host, dkprof),
      start: emulatorGeneration,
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
    // a workspace's emulator section always names a firmware
    if (!status())
      return workspace?.hasEmulator() && isStopped(workspace.emulatorLifecycle(), workspace.emulatorCardHeld())
        ? 'stopped'
        : 'no firmware';
    if (paused()) return 'paused';
    const unavailable = audio()?.idle_unavailable;
    if (unavailable) return `idle unavailable: ${unavailable}`;
    return audio()?.idle ? 'idle' : phase() || 'running';
  };

  /** The Metrics view of the Performance instrument: what the emulator measures, polled once a second, and two test actions. */
  const metrics = (
    <div class="card-body metrics">
      <p class="poll">1 s poll</p>
      <Show when={!status()}>
        <p class="note">The emulator is not running.</p>
      </Show>
      <dl>
        <Reading name="Firmware">{status() ? `${status()!.device} ${status()!.version} · ${phase()}` : '—'}</Reading>
        <Reading name="Instructions">{status()?.icount.toLocaleString() ?? '—'}</Reading>
        <Reading name={audioProcessor()}>{dspLine(info()?.dsp, audioProcessor())}</Reading>
        <Reading name="Audio output">
          {audio()?.output_device ?? (audio()?.setup_needed ? 'no audio for this firmware' : '—')}
        </Reading>
        <Reading name="Speed">{rate() !== undefined ? `${rate()!.toFixed(2)}× real time (recent)` : '—'}</Reading>
        <Reading name="Underruns" warn={(sink()?.underrun_events ?? 0) > 0}>
          {sink()?.underrun_events ?? 0}
        </Reading>
        <Reading name="DSP cost">
          {typeof audio()?.dsp_tiers?.dsp_cpu_per_audio_s === 'number'
            ? `${audio()!.dsp_tiers!.dsp_cpu_per_audio_s!.toFixed(2)} CPU s / audio s`
            : '—'}
        </Reading>
        <Reading name="Produced">{audio() ? `${audio()!.source_audio_seconds.toFixed(2)} s` : '—'}</Reading>
        <Reading name="CF load">{load_() ? `${Math.round(load_()!.cf.real_pct)} %` : '—'}</Reading>
        <Reading
          name="DSP load (est.)"
          title="Estimated load of the real chip. The model figure counts one cycle per instruction."
        >
          {load_()?.dsp
            ? `${Math.round(load_()!.dsp!.real_pct)} % est. (worst ${Math.round(load_()!.dsp!.real_high_pct)} %), model ${Math.round(load_()!.dsp!.model_pct)} %`
            : '—'}
        </Reading>
        <Reading name="DSP window peak" title="Highest estimated DSP load since the meter reset.">
          {load_()?.dsp?.peak_pct !== undefined ? `${Math.round(load_()!.dsp!.peak_pct!)} % est.` : '—'}
        </Reading>
      </dl>
      <Show when={statusMessage.text()}>
        <p class="note">{statusMessage.text()}</p>
      </Show>
    </div>
  );

  const readings = () =>
    isEmulator() ? (
      metrics
    ) : (
      <div class="card-body metrics">
        <dl>
          <Reading name="CF load">{percent(remoteHealth()?.cpu)}</Reading>
          <Reading name="DSP load">{percent(remoteHealth()?.dsp)}</Reading>
          <Reading name="DSP peak">{percent(remoteHealth()?.peak)}</Reading>
          <Reading name="Last sample received">
            {remoteHealth() ? new Date(remoteHealth()!.received).toLocaleTimeString() : '—'}
          </Reading>
        </dl>
      </div>
    );

  createEffect(() => {
    if (outsideApp())
      notices.post({
        key: 'outside-app',
        tone: 'error',
        text: 'This page is the desktop app’s console; start it with mise run workbench.',
      });
  });

  const shellView = () => (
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
        router={router}
        status={
          // the DSP page's own header shows it there
          <Show when={page() !== 'dsp' && recording.headline()}>
            <RecordingStatus
              recording={recording}
              show={() => {
                setPage('dsp');
                recording.open();
              }}
            />
          </Show>
        }
        emulatorDetail={status() ? `${status()!.device.toUpperCase()} ${status()!.version}` : undefined}
        onError={reportError}
        targetWorkspace={workspace}
        targetEmulatorFiles={{
          watching: firmware.watching,
          toggleWatching: firmware.toggleWatching,
          firmwarePath: () => {
            const saved = workspace?.saved()?.document.emulator?.firmware.path;
            // an empty saved path falls through to the loaded file too
            if (saved) return saved;
            return firmware.source()?.path;
          },
          canLoadSampleFolder: () => {
            const id = workspace?.saved()?.document.device;
            return (
              !workspace?.empty() &&
              id !== undefined &&
              registry.ids.includes(id) &&
              registry.get(id).capabilities.card === 'path-fs' &&
              !!runtime()?.cards
            );
          },
        }}
        workspace={
          <Show when={workspaceMenuVisible() && workspace}>
            {(current) => (
              <WorkspaceMenu
                workspace={current()}
                router={router}
                platform={platform}
                api={(api) => (workspaceMenu = api)}
              />
            )}
          </Show>
        }
        run={
          <Show when={isEmulator() && workspace}>
            {(current) => (
              <RunControls
                firmware={{ ...firmware, ...controls }}
                platform={platform}
                device={device()}
                session={current()}
                hasCheckpoint={!!workspace?.saved()?.document.emulator?.resume}
                checkpointMs={workspace?.saved()?.document.emulator?.resume?.savedMs}
                loaded={app.inventory.modules()}
                router={router}
                onSaveDiagnostics={() => void saveDiagnostics()}
                onEditDefaults={() => showSettings('settings-workspaces')}
              />
            )}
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

      <div class="work" data-testid="work-area">
        <div class="page-area" style={{ 'min-height': `${PAGE_MIN_PX}px` }}>
          <Notices notices={notices} />
          <div class="shell">
            <Navigation
              open={layout.sidebarOpen()}
              page={page()}
              modules={modulePages()}
              moduleId={moduleId()}
              explore={!exploreUnavailable(props.host)}
              onToggle={() => router.run('sidebar')}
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
            <div class="content" data-testid="page-content">
              <Show when={workspace}>
                {(current) => (
                  <>
                    <WorkspaceDraftDialog workspace={current()} />
                    <WorkspaceConfirm confirm={workspaceConfirm} />
                  </>
                )}
              </Show>
              <Suspense
                fallback={
                  <p class="note" role="status">
                    Loading…
                  </p>
                }
              >
                {/* The faceplate stays mounted behind the Transfer and Remote pages: the emulator, its audio and the snapshot pump run on. */}
                <div class="emu-page" hidden={page() !== 'run'}>
                  <div class="emu-row">
                    <main
                      hidden={!isEmulator()}
                      class="stage"
                      data-testid="device-stage"
                      aria-label={`${panel().name} front panel`}
                      style={{ visibility: booting() && !knownDevice() ? 'hidden' : undefined }}
                    >
                      <Show when={screenFocus.focused()}>
                        <ScreenFocusView source={screenFrame} onRestore={screenFocus.exit} />
                      </Show>
                      <div class="surface" data-testid="device-surface" hidden={screenFocus.focused()}>
                        <LivePanel
                          panel={panel()}
                          screen={screenFrame}
                          onEnlarge={() => {
                            live?.releaseAll();
                            screenFocus.enter();
                          }}
                          runtime={runtime}
                          onError={reportError}
                          displayAction={
                            workspace &&
                            (() => (
                              <StartEmulatorButton
                                router={router}
                                selected={isEmulator()}
                                lifecycle={workspace.emulatorLifecycle()}
                                cardHeld={workspace.emulatorCardHeld()}
                              />
                            ))
                          }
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
                  rig={props.host.dspQuality}
                  baseline={baseline}
                  revealFailure={() => showInDock('Test result')}
                  recordingTarget={recordingTarget()}
                  recording={recording}
                  workspace={workspace?.dspWorkspace()}
                  saveDsp={workspace?.saveDsp}
                />
                <Show when={page() === 'transfer'}>
                  <TransferPage
                    onEmulator={() => setPage('run')}
                    onFlash={openFlash}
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
                          <CardPanel host={props.host} reload={controls.reset} logWriter={logWriter} />
                        </Show>
                      }
                    />
                  )}
                </Show>
                <ExplorePage
                  shown={page() === 'explore'}
                  host={props.host}
                  request={exploreRequest()}
                  source={symbolSource()}
                  imageRevision={isEmulator() ? info() : connectionState()}
                  imageFor={(source) => selectedSymbolImage(props.host, source)}
                  settings={() => setPage('settings')}
                  returnTo={returnPoint.label()}
                  back={returnPoint.back}
                  databasesChanged={functionLocator.forget}
                  liveRun={liveRun}
                  installDebug={installDebug}
                  captures={targetCaptures}
                  stageFiles={stageFiles}
                  calibrations={calibrations}
                />
                <Show when={page() === 'firmware'}>
                  <FirmwarePage />
                </Show>
                <SettingsPage
                  shown={page() === 'settings'}
                  host={props.host}
                  platform={platform}
                  appearance={props.appearance}
                  startup={firmware}
                  buildInfo={buildInfo()}
                  keyHints={keyHints}
                  device={device()}
                  router={router}
                  symbols={{
                    source: symbolSource(),
                    imageRevision: isEmulator() ? info() : connectionState(),
                    imageFor: (binding) => selectedSymbolImage(props.host, binding),
                    targetName: targetLabel(target()),
                    openCatalog: catalogUnavailable(props.host)
                      ? undefined
                      : (sha256) => openExplore({ view: 'catalog', sha256 }),
                  }}
                />
              </Suspense>
            </div>
            <Show when={!app.target.switching() && selected()} keyed>
              {(source) => (
                <SidePanels
                  dock={layout}
                  host={props.host}
                  profiler={profiler}
                  stageFiles={stageFiles}
                  calibrations={calibrations}
                  captures={targetCaptures}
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
                    catalogUnavailable(props.host)
                      ? undefined
                      : (path, sha256, entry, from) => openExplore({ view: 'catalog', path, sha256, entry }, from)
                  }
                  active={!isEmulator() || emulatorLoaded()}
                  starting={emulatorStarting()}
                  source={source}
                />
              )}
            </Show>
          </div>
        </div>
        <InstrumentDock
          dock={layout}
          available={(instrument) => {
            if (instrument === 'Scope' || instrument === 'Spectrum') return !!analyzerFeed;
            // the tab comes with the first failure that is opened
            return instrument !== 'Test result' || !!baseline?.results.selected();
          }}
          onDragging={setDockDrag}
          render={(instrument) => (
            <Switch>
              <Match when={instrument === 'Test result'}>
                <Show when={baseline} keyed>
                  {(held) => <FailureDrawer results={held.results} speaker={speaker} />}
                </Show>
              </Match>
              <Match when={instrument === 'MIDI'}>
                <MidiPanel panel={midi} />
              </Match>
              <Match when={instrument === 'Log'}>
                <div class="log-drawer log-body" data-testid="log-drawer">
                  <LogPanel
                    host={props.host}
                    follow={logFollow}
                    log={log}
                    emulatorRunning={props.logSources?.emulator.running ?? (() => emulatorLoaded())}
                    devicePort={props.logSources?.device.port ?? lastMidiPort}
                  />
                </div>
              </Match>
              <Match when={instrument === 'Performance'}>
                <PerformancePanel
                  points={utilization().points()}
                  now={now()}
                  estimated={isEmulator()}
                  view={performanceView()}
                  setView={setPerformanceView}
                  showProfile={showProfile}
                  recording={spanRecording()}
                  savedPerformance={savedPerformance}
                  activeTarget={selected().target.kind !== 'none' && (!isEmulator() || emulatorLoaded())}
                  metrics={readings()}
                />
              </Match>
              <Match when={analyzerFeed}>
                {(feed) => (
                  <AnalyzerPanel
                    feed={feed()}
                    mode={instrument === 'Spectrum' ? 'Spectrum' : 'Scope'}
                    target={selected().target}
                  />
                )}
              </Match>
            </Switch>
          )}
        />
      </div>

      <StatusBar
        isEmulator={isEmulator()}
        inactive={isEmulator() ? paused() || !emulatorLoaded() || !!booting() : connection().state !== 'connected'}
        label={statusLabel()}
        remoteAudio={<Show when={remoteAudio}>{(audio) => <RemoteAudio audio={audio()} source={selected} />}</Show>}
        measuring={<MeasuringStatus run={liveRun} />}
        outputDevice={audio()?.output_device}
        dspOff={isEmulator() && emulatorLoaded() && dspHere() && info()?.dsp?.enabled === false}
        rate={rate()}
        starting={starting()}
        buildInfo={buildInfo()}
        underrunRate={underrunsPerMinute()}
        load={load_()}
        remoteHealth={remoteHealth()}
        currentJob={currentJob()}
        assets={app.env.assets.groups()}
        jobCount={jobs().list.length}
        statusMessage={statusMessage.text()}
        unreadErrors={log.unread()}
        onShowPerformance={showPerformance}
        onShowLog={() => showInDock('Log')}
        onOpenFlash={openFlash}
        onShowPgo={() => showSettings('settings-performance')}
      />
      <KeyHints held={keyHints.held} platform={platform} />
    </div>
  );
  // the view is made inside the provider, so its address links find the context
  return <AddressLinksContext.Provider value={addressLinks}>{shellView()}</AddressLinksContext.Provider>;
}
