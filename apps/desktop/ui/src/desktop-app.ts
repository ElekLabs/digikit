// The desktop workbench's apps: the Transfer app (target, connection, jobs, page state) and the Firmware app on it, built once at startup from
// the Host (host/host.ts) and the webview's storage. main.tsx gives them to the pages (packages/workbench-core/ui/transfer/AppProvider.tsx).
import { DkSession } from '@digi/dk-session';
import type { Edition } from '@digi/workbench-core/edition/edition.ts';
import { createAssetStatus } from '@digi/workbench-core/assets/asset-status.ts';
import { logAssetBuilds } from '@digi/workbench-core/assets/asset-log.ts';
import { createFirmwareApp, type FirmwareApp } from '@digi/workbench-core/firmware/app.ts';
import { localStorageKeyValue, type KeyValue } from '@digi/workbench-core/storage.ts';
import { createTransferApp, type TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { runTransfer } from '@digi/workbench-core/transfer/run-transfer.ts';
import { createSamplesApp } from '@digi/workbench-core/transfer/samples/app.ts';
import { createSamplesSlot } from '@digi/workbench-core/ui/transfer/samples/slot.tsx';
import { createSessionHub } from '@digi/workbench-core/transfer/session-core.ts';
import { createEmulatorActions } from './emulator/emulator-actions';
import { createRecording, type Recording } from './dsp-page/recording/recording';
import { keyValueJournal } from '@digi/workbench-core/audition/test-project.ts';
import { createSpeaker, type Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import { createDesktopEnv, type ModuleBuildDeps } from './desktop-env';
import { createCompileWorkers } from './workers';
import { hostWasmSource } from './desktop-wasm';
import { realCompiler } from './modules/real-compiler';
import { indexedDbBlobStore } from '@digi/workbench-core/blob-store.ts';
import { createDesktopFirmwareEnv } from './firmware/desktop-firmware';
import { createLayout, type LayoutOwner } from './layout/layout';
import { WIDE_PX } from './layout/dock-layout';
import type { LogStore } from '@digi/workbench-core/log/log-store.ts';
import { createLog, createLogView, type LogReader, type LogWriter } from './log/log';
import type { Host } from '@digi/workbench-core/host/host.ts';

export interface DesktopApps {
  app: TransferApp;
  firmware: FirmwareApp;
  /** What is shown around the workbench: the dock, the inspector, the sidebar. */
  layout: LayoutOwner;
  log: LogReader;
  logWriter: LogWriter;
  /** The entries both are views over; the Transfer page's banner reads them too. */
  logStore: LogStore;
  emulatorActions: ReturnType<typeof createEmulatorActions>;
  /** What is heard of DSP results and takes: one sound at a time. */
  speaker: Speaker;
  /** "Record from target" of the DSP page: it goes on whatever the workbench shows. */
  recording: Recording;
}

/** The module build of the real app: its compiler waits through the same asset status the app shows. */
function desktopModuleBuild(host: Host): ModuleBuildDeps {
  const assets = createAssetStatus(() => host.firmware.assetStatus());
  return {
    assets,
    compiler: realCompiler(assets, hostWasmSource(host), createCompileWorkers()),
    blobs: indexedDbBlobStore('digikit-desktop', 'module-builds'),
  };
}

/** `edition` is resolved before this runs (edition/host-edition.ts `resolveEdition`), so a boot at startup sees the real lists. */
export function createDesktopApps(
  host: Host,
  edition: Edition,
  storage: KeyValue = localStorageKeyValue(),
  sessions = createSessionHub((transport, opts) => new DkSession(transport, { timeoutMs: 6000, ...opts })),
  modules: ModuleBuildDeps = desktopModuleBuild(host),
): DesktopApps {
  const layout = createLayout(storage, { wide: window.innerWidth >= WIDE_PX });
  const tools = createLog(storage, createLogView(layout));
  const emulatorActions = createEmulatorActions();
  let app!: TransferApp;
  const getApp = () => app;
  const samples = createSamplesApp({
    fs: host.fs,
    firmware: host.firmware,
    storage,
    getTarget: () => getApp().target,
    getState: () => getApp().state,
    getConnection: () => getApp().connection,
    getBulk: () => getApp().env.bulk,
    run: (what, job) => runTransfer(getApp(), what, job),
    writer: tools.logWriter,
  });
  app = createTransferApp(
    createDesktopEnv(
      host,
      getApp,
      tools.logWriter,
      tools.logStore,
      createSamplesSlot(samples),
      emulatorActions.reloadWithRuntime,
      modules,
    ),
    { storage, sessions },
  );
  // the background build's starts and ends are lines of the Log; subscribed before the first answer of the host
  logAssetBuilds(modules.assets, app.env.logJob);
  void modules.assets.refresh();
  const speaker = createSpeaker();
  return {
    ...tools,
    layout,
    emulatorActions,
    app,
    speaker,
    recording: createRecording(app.jobs, speaker, keyValueJournal(storage)),
    firmware: createFirmwareApp(createDesktopFirmwareEnv(host, getApp, tools.logWriter, emulatorActions, edition), app),
  };
}
