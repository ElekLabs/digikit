import { createPreviewStores } from './module-store';
import { createAssetStatus } from '@digi/workbench-core/assets/asset-status.ts';
import type { EmuRpc } from '@digi/workbench-core/host/host.ts';
import { bindModuleFiles } from '@digi/workbench-core/module-ui/module-files.ts';
import { createPreviewChannels } from './module-channels';
import { previewPageLoaders } from './module-page-loaders';
import { previewSettingsSchemas } from './module-schemas';
import { firmwarePort, midi as firmwareMidi, patchkitWasm } from './firmware-mock';
import { DkNeeds } from '@digi/workbench-core/modules/dkneeds.ts';
import { emulator } from './tauri-mock';
import { createPreviewSymbols } from './symbols-mock';
import { createDesktopApps } from '../src/desktop-app';
import { supportsDevice } from '../src/modules/default-modules-data';
import { resolveEdition } from '@digi/workbench-core/edition/host-edition.ts';
import { previewHome } from './preview-home';
import { createTauriHost } from '../src/host/tauri-host';
import type { WorkbenchEnvironment } from '../src/startup/workbench-environment';
import { memoryBlobStore } from '@digi/workbench-core/blob-store.ts';
import { localStorageKeyValue } from '@digi/workbench-core/storage.ts';
import { SAMPLE_FOLDER_KEY } from '@digi/workbench-core/transfer/samples/source.ts';
import { createPreviewAnalyzer } from './analyzer-mock';
import { previewFirmware } from './default-modules-mock';
import { previewCompiler } from './module-compiler-mock';
import { createPreviewLibrary } from './module-library';
import { previewSessions } from './remote-mock';
import { previewUtilizationSeed } from './emulator-mock';
import { previewLog } from './runtime-log-mock';
import { createPreviewNames } from './runtime-names-mock';
import { createTargetCaptures } from '@digi/workbench-core/profile/target-captures.ts';
import { PARAMS, SAMPLES_ROOT, bindSimApp, control, sim } from './sim';

export async function createWorkbenchEnvironment(): Promise<WorkbenchEnvironment> {
  const query = new URLSearchParams(location.search);
  const transferFixture = PARAMS.some((name) => query.has(name)) || query.has('lib');
  const page = query.get('page') ?? (transferFixture ? 'transfer' : undefined);
  const fixture = createPreviewLibrary();
  const stores = createPreviewStores(
    fixture,
    patchkitWasm().then((wasm) => DkNeeds.create(wasm)),
  );
  firmwareMidi.readCard(stores.loadedModules);
  const base = createTauriHost();
  const rpc: EmuRpc = {
    async call<T>(method: string, params?: Record<string, unknown>, session?: number) {
      const result = await base.rpc.call<T>(method, params, session);
      if (method === 'firmware.load' || method === 'restart' || method === 'dev.reload') {
        await stores.restart('emulator');
      }
      return result;
    },
  };
  const host = {
    ...base,
    firmware: {
      ...base.firmware,
      systemPackage: undefined,
      // the build versions hash the toolchain's inputs bundle; the preview's compiler needs none, so a fixed one stands for it
      toolchainFile: async (name: string) =>
        name === 'inputs.bin' ? new TextEncoder().encode('preview inputs').buffer : base.firmware.toolchainFile(name),
    },
    rpc,
    library: fixture.library,
    analyzer: createPreviewAnalyzer(),
    symbols: createPreviewSymbols(
      query.has('symbolReleases'),
      query.has('noMainDb'),
      query.get('pathDevice'),
      query.get('pathRelease'),
    ),
  };
  const storage = localStorageKeyValue();
  if (sim.folder === 'none') storage.remove(SAMPLE_FOLDER_KEY);
  else storage.set(SAMPLE_FOLDER_KEY, SAMPLES_ROOT);
  const apps = createDesktopApps(
    host,
    (await resolveEdition(host, supportsDevice)).edition,
    storage,
    previewSessions(stores, emulator.hasRuntime),
    {
      blobs: memoryBlobStore(),
      compiler: previewCompiler(fixture),
      assets: createAssetStatus(() => host.firmware.assetStatus()),
    },
  );
  bindSimApp(apps.app);
  if (page === 'firmware') {
    apps.app.target.startOn({ kind: 'midi', port: firmwarePort });
  } else if (page === 'remote' || page === 'transfer' || (page === 'files' && !query.has('card'))) {
    apps.app.target.startOn({
      kind: 'midi',
      port: page === 'remote' ? 'Elektron Digitone II' : 'Elektron Digitakt II',
    });
  } else if (page === 'emulator' || query.has('card')) {
    apps.app.target.startOn({ kind: 'emulator' });
  }
  if (query.has('mode')) apps.app.state.setMode(sim.mode);
  (window as unknown as { __sim: typeof control }).__sim = control;
  // a shot gives the signal path a recorded `dk.profile/1` capture
  const targetCaptures = createTargetCaptures();
  (window as unknown as { __capture: (profile: object) => void }).__capture = (profile) =>
    targetCaptures.keep(apps.app.target.target(), profile);

  return {
    host,
    apps: query.has('defmods') ? { ...apps, firmware: previewFirmware(apps) } : apps,
    options: {
      browserPreview: true,
      targetCaptures,
      moduleChannels: createPreviewChannels(
        previewSettingsSchemas(),
        ({ module, current }) => bindModuleFiles(module.name, apps.app.target.bindSession(), current),
        undefined,
        async (files) => {
          const w = window as unknown as { __savedFiles?: { folder: string; names: string[] }[] };
          const folder = `${previewHome}/Downloads`;
          (w.__savedFiles ??= []).push({ folder, names: files.map((f) => f.name) });
          return { saved: files.length, cancelled: false, where: folder };
        },
      ),
      modulePageLoaders: previewPageLoaders,
      ...(query.has('perfHistory')
        ? { utilizationSeed: (now: number) => previewUtilizationSeed(now, Number(query.get('perfHistory'))) }
        : {}),
      initialPage:
        page === 'transfer' || page === 'files' || page === 'explore' || page === 'firmware' || page === 'settings'
          ? page
          : undefined,
      ...(page === 'log'
        ? {
            initialDockHeight: Number(query.get('logh') ?? 360),
            logSources: {
              emulator: {
                running: previewLog.emulatorRunning,
                session: async () => previewLog.emulator,
                makeNames: () => createPreviewNames(host.firmware),
              },
              device: {
                port: previewLog.devicePort,
                session: async () => previewLog.device,
                present: async () => true,
              },
            },
          }
        : {}),
    },
  };
}
