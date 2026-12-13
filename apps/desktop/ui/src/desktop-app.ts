// The desktop workbench's apps: the Transfer app (target, connection, jobs, page state) and the Firmware app on it, built once at startup from
// the Host (host/host.ts) and the webview's storage. main.tsx gives them to the pages (packages/workbench-core/ui/transfer/AppProvider.tsx).
import { createSignal } from 'solid-js';
import { DkSession } from '@digi/dk-session';
import type { Edition } from '@digi/workbench-core/edition/edition.ts';
import { createFirmwareApp, type FirmwareApp } from '@digi/workbench-core/firmware/app.ts';
import { localStorageKeyValue, type KeyValue } from '@digi/workbench-core/storage.ts';
import { createTransferApp, type TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { runTransfer } from '@digi/workbench-core/transfer/run-transfer.ts';
import { createSamplesApp } from '@digi/workbench-core/transfer/samples/app.ts';
import { createSamplesSlot } from '@digi/workbench-core/ui/transfer/samples/slot.tsx';
import { createSessionHub } from '@digi/workbench-core/transfer/session-core.ts';
import { createEmulatorActions } from './emulator-actions';
import { createDesktopEnv, type ModuleBuildDeps } from './desktop-env';
import { createCompileWorkers } from './workers';
import { hostWasmSource } from './desktop-wasm';
import { realCompiler } from './real-compiler';
import { indexedDbBlobStore } from '@digi/workbench-core/blob-store.ts';
import { createDesktopFirmwareEnv } from './desktop-firmware';
import { createDock, type Dock } from './dock';
import { WIDE_PX } from './dock-layout';
import { createLog, createLogView, type LogReader, type LogWriter } from './log';
import type { Host } from '@digi/workbench-core/host/host.ts';

export interface DesktopApps {
  app: TransferApp;
  firmware: FirmwareApp;
  dock: Dock;
  /** The shell says whether the dock is on screen (a workspace page): the Log marks errors seen only then. */
  setDockVisible(visible: boolean): void;
  log: LogReader;
  logWriter: LogWriter;
  emulatorActions: ReturnType<typeof createEmulatorActions>;
}

/** `edition` is resolved before this runs (edition/host-edition.ts `resolveEdition`), so a boot at startup sees the real lists. */
export function createDesktopApps(
  host: Host,
  edition: Edition,
  storage: KeyValue = localStorageKeyValue(),
  sessions = createSessionHub((transport, opts) => new DkSession(transport, { timeoutMs: 6000, ...opts })),
  modules: ModuleBuildDeps = {
    compiler: realCompiler(host, hostWasmSource(host), createCompileWorkers()),
    blobs: indexedDbBlobStore('digikit-desktop', 'module-builds'),
  },
): DesktopApps {
  const dock = createDock(storage, { wide: window.innerWidth >= WIDE_PX });
  const [dockVisible, setDockVisible] = createSignal(false);
  const tools = createLog(storage, createLogView(dock, dockVisible));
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
      createSamplesSlot(samples),
      emulatorActions.reloadWithRuntime,
      modules,
    ),
    { storage, sessions },
  );
  return {
    ...tools,
    dock,
    setDockVisible,
    emulatorActions,
    app,
    firmware: createFirmwareApp(createDesktopFirmwareEnv(host, getApp, tools.logWriter, emulatorActions, edition), app),
  };
}
