// The real Host: the only module that imports Tauri's `invoke` (a lint rule keeps it so). Bytes go as the raw request body with the
// small arguments in headers, as the Rust commands take them (`tauri::ipc::Request`); the names and arguments follow the Rust signatures.
import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { SaveResult } from '@digi/module-ui';
import { createSaveFiles } from './save-files';
import { createFirmwareSymbols } from '../firmware/firmware-symbols';
import type {
  FirmwareDatabase,
  FirmwareFunction,
  FirmwareLocation,
  FirmwareParameter,
  FirmwarePage,
  FirmwareCodeMap,
  FirmwareMatches,
} from '@digi/workbench-core/host/firmware-index.ts';
import { localStorageKeyValue } from '@digi/workbench-core/storage.ts';
import type { DspQualityProgress, DspBaselineProgress } from '@digi/workbench-core/host/dsp-quality.ts';
import { takeCheckRequest, type CheckTakes } from '@digi/workbench-core/host/target-fixture.ts';
import { mountFailure } from './mount-failure';
import {
  readWorkspaceDocument,
  readWorkspaceEmulator,
  readWorkspaceWritten,
  type NativeMenuCommand,
  type NativeMenuSpec,
  type SavedWorkspace,
  type WorkspaceMount,
} from '@digi/workbench-core/host/workspace.ts';
import type { AppLogRecord, EmuRpc, Host, SymbolImageMap, SymbolRelease } from '@digi/workbench-core/host/host.ts';

const checked = (workspace: SavedWorkspace): SavedWorkspace => ({
  ...workspace,
  document: readWorkspaceDocument(workspace.document),
});
const read = async (pending: Promise<SavedWorkspace>) => checked(await pending);

const timeout = (ms: number) => ({ timeoutMs: Math.max(1, Math.round(ms)) });

/** `reportPage`: the HTML page that exports are made from, built with the app. */
export function createTauriHost(build: { reportPage?: () => Promise<string> } = {}): Host {
  const rpc: EmuRpc = {
    call: <T>(method: string, params: Record<string, unknown> = {}, session?: number) =>
      invoke<T>('emu_call', { method, params, session: session ?? null }),
  };
  // Commands from a closing drawer and a newly opened one must reach the
  // native observer in issue order, even across component lifetimes.
  let analyzerTail = Promise.resolve();
  function analyzerCall<T>(command: string, args: Record<string, unknown>): Promise<T> {
    const result = analyzerTail.then(() => invoke<T>(command, args));
    analyzerTail = result.then(
      () => {},
      () => {},
    );
    return result;
  }
  // The checks and the takes go as one raw JSON body (the takes base64); the native side evaluates them with no run.
  const checkTakes: CheckTakes = (checks, takes) =>
    invoke('dsp_check_takes', new TextEncoder().encode(JSON.stringify(takeCheckRequest(checks, takes))));
  // Catalog requests stay ordered across tab unmounts so an older request cannot replace the active frame.
  let catalogTail = Promise.resolve();
  // the native menu, in order: a late older spec never replaces a newer one
  let menuTail = Promise.resolve();
  function setMenu(spec: NativeMenuSpec) {
    const result = menuTail.then(() => invoke<void>('workbench_menu_set', { spec }));
    menuTail = result.catch(() => {});
    return result;
  }
  function catalogFrame(path: string, sha256: string, entry?: number) {
    const result = catalogTail.then(() => invoke<string>('symbols_catalog_frame', { path, sha256, entry }));
    catalogTail = result.then(
      () => {},
      () => {},
    );
    return result;
  }
  return {
    rpc,
    logs: {
      // the host keeps the records until the page says it listens
      onRecord: async (receive) => {
        const stop = await listen<AppLogRecord>('app-log', ({ payload }) => receive(payload));
        await invoke('app_log_ready');
        return stop;
      },
    },
    workspaces: {
      onMenuCommand: (receive) =>
        listen<NativeMenuCommand>('workbench-menu-command', ({ payload }) => receive(payload)),
      setMenu,
      // the host holds the quit back until the page says (workspace/quit.rs): the page resets it when it starts, then the acknowledgement,
      // then the decision. A request that comes while the page decides is acknowledged and left to the decision that runs.
      onQuitRequested: async (decide) => {
        await invoke('workspace_quit_listen');
        let deciding = false;
        const fallback = () => invoke('workspace_quit_fallback').catch(() => {});
        return listen('workbench-quit-requested', async () => {
          // a failed acknowledgement, like a failed decision or quit, never traps the user: the host's fallback persists the tracked document and exits;
          // while a decision is pending the fallback is the decision's to take, so a repeated request does nothing
          try {
            await invoke('workspace_quit_ack');
          } catch {
            if (!deciding) await fallback();
            return;
          }
          if (deciding) return;
          deciding = true;
          try {
            const decision = await decide();
            // the fallback route is also the page's own way to leave the keeping to the host
            if (decision === 'keep') await fallback();
            else await invoke('workspace_quit', { confirm: decision === 'quit' });
          } catch {
            await fallback();
          } finally {
            deciding = false;
          }
        });
      },
      pick: (kind, name) => invoke('workspace_pick', { kind, name }),
      open: (file) => read(invoke('workspace_open', { file })),
      create: (input) => read(invoke('workspace_create', { input })),
      mount: async (root, document, firmware) => {
        try {
          return await invoke<WorkspaceMount>('workspace_mount', { root, document, firmware });
        } catch (failure) {
          throw mountFailure(failure);
        }
      },
      release: (card) => invoke('workspace_release', { card }),
      cardOwner: (card) => invoke('workspace_card_owner', { card }),
      resumePair: (root, document, card) => invoke('workspace_resume_pair', { root, document, card }),
      persist: async ({ card, ...input }) =>
        readWorkspaceWritten(await invoke('workspace_persist', { input: { ...input, card: card ?? null } })),
      saveAs: async ({ card, from, ...input }) =>
        readWorkspaceWritten(
          await invoke('workspace_save_as', {
            input: { ...input, card: card ?? null, from: from ?? null },
          }),
        ),
      copyDspReport: (root, module, source) => invoke('workspace_copy_dsp_report', { root, module, source }),
      preserve: (card) => invoke('workspace_preserve', { card }),
      slotRoot: () => invoke('workspace_slot_root'),
      driveSelection: (device) => invoke('workspace_drive_selection', { device }),
      createUnsaved: (input) => read(invoke('workspace_create_unsaved', { input })),
      digest: (card) => invoke('workspace_card_digest', { card }),
      track: (document, root) => invoke('workspace_track', { document, root }),
      createHardware: (root, name, device, port) =>
        read(invoke('workspace_create_hardware', { root, name, device, port })),
      openSlot: () => read(invoke('workspace_open_slot')),
      resetSlot: () => read(invoke('workspace_reset_slot')),
      createUnsavedHardware: (device, port) => read(invoke('workspace_create_unsaved_hardware', { device, port })),
      addEmulator: async (root, firmware, runtime, dsp) => {
        const added = await invoke<{ device: string; emulator: unknown }>('workspace_add_emulator', {
          root,
          firmware,
          runtime,
          dsp,
        });
        return { device: added.device, emulator: readWorkspaceEmulator(added.emulator) };
      },
      replaceCard: async (root, firmware, runtime, dsp, kind, input) =>
        readWorkspaceEmulator(await invoke('workspace_replace_card', { root, firmware, runtime, dsp, kind, input })),
      exportCard: (root, document, destination) => invoke('workspace_export_card', { root, document, destination }),
      revealCard: (root, document) => invoke('workspace_reveal_card', { root, document }),
      refollow: (root) => invoke('workspace_refollow', { root }),
      revealFirmware: (root) => invoke('workspace_reveal_firmware', { root }),
      restoreRecovery: async (_root, id) => readWorkspaceDocument(await invoke('workspace_read_working', { id })),
      discardRecovery: (id) => invoke('workspace_discard_working', { id }),
    },
    symbols: createFirmwareSymbols(localStorageKeyValue(), {
      pick: (kind) => invoke<string | null>('symbols_pick', { kind }),
      read: (kind, path) => invoke<SymbolImageMap[]>('symbols_read', { kind, path }),
      releases: () => invoke<SymbolRelease[]>('symbols_releases'),
      catalogFrame,
      openReview: (path, sha256, entry) => invoke<void>('symbols_open_review', { path, sha256, entry }),
      index: {
        databases: (source) => invoke<FirmwareDatabase[]>('firmware_index_databases', { source }),
        list: (source, query) => invoke<FirmwarePage>('firmware_index_list', { source, query }),
        function: (source, cpu, entry, via) =>
          invoke<FirmwareFunction | null>('firmware_index_function', { source, cpu, entry, via }),
        parameter: (source, id) => invoke<FirmwareParameter | null>('firmware_index_parameter', { source, id }),
        codeMap: (source, cpu) => invoke<FirmwareCodeMap>('firmware_index_code_map', { source, cpu }),
        matches: (source, text) => invoke<FirmwareMatches>('firmware_index_matches', { source, text }),
        locate: (source, addresses) => invoke<FirmwareLocation[]>('firmware_index_locate', { source, addresses }),
      },
    }),
    analyzer: {
      open: (source) => analyzerCall('analyzer_open', { source }),
      read: (id) => analyzerCall('analyzer_read', { id }),
      close: (id) => analyzerCall('analyzer_close', { id }),
    },
    dspCapture: {
      start: (source) => invoke('dsp_capture_start', { source }),
      finish: (id, cancel) => invoke('dsp_capture_finish', { id, cancel }),
    },
    pgo: {
      train: (device, onLine) => invoke('dev_pgo_train', { device, lines: new Channel<string>(onLine) }),
    },
    dspQuality: {
      listModules: () => invoke('dsp_quality_modules'),
      listReports: (module) => invoke('dsp_quality_reports', { module }),
      listTargetScenarios: (module) => invoke('dsp_target_scenarios', { module }),
      checkTakes,
      targetFixture: {
        prepare: (module, device, options) =>
          invoke('dsp_fixture_prepare', {
            module,
            device,
            projectFlow: options?.projectFlow === true,
          }),
        open: (run, phase) => invoke('dsp_fixture_open', { run, phase }),
        rpc: (run, method, params = {}) => invoke('dsp_fixture_rpc', { run, method, params }),
        captureStart: (run) => invoke('dsp_fixture_capture_start', { run }),
        captureFinish: (run, id, cancel) => invoke('dsp_fixture_capture_finish', { run, id, cancel }),
        reserveRun: (module, device) => invoke('dsp_run_reserve', { module, device }),
        publishTake: (run, name, pcm) =>
          invoke('dsp_fixture_publish_take', new Uint8Array(pcm), {
            headers: { 'x-run': run, 'x-name': name, 'x-rate': '48000' },
          }),
        publishReport: (run, json) =>
          invoke('dsp_fixture_publish_report', new TextEncoder().encode(json), {
            headers: { 'x-run': run },
          }),
        publishScreen: (run) => invoke('dsp_fixture_publish_screen', { run }),
        close: (run) => invoke('dsp_fixture_close', { run }),
        release: (run) => invoke('dsp_fixture_release', { run }),
        checkTakes,
      },
      run: (module, onProgress) =>
        invoke('dsp_quality_run', {
          module,
          progress: new Channel<DspQualityProgress>(onProgress),
        }),
      baseline: {
        load: (module) => invoke('dsp_baseline_load', { module }),
        digest: (module, plans) => invoke('dsp_baseline_digest', { module, plans: JSON.stringify(plans) }),
        declare: (module, quick, job) => invoke('dsp_baseline_declare', { module, quick, job }),
        run: (job, module, quick, plans, onProgress) =>
          invoke('dsp_baseline_run', {
            job,
            module,
            quick,
            plans: JSON.stringify(plans),
            progress: new Channel<DspBaselineProgress>(onProgress),
          }),
        cancel: (job) => invoke('dsp_baseline_cancel', { job }),
        open: () => invoke('dsp_baseline_open'),
        export: async (json, format, look, name) => {
          if (format === 'html' && !build.reportPage) throw new Error('This app has no report page.');
          const template = format === 'html' ? await build.reportPage!() : null;
          return invoke('dsp_baseline_export', { json, format, template, ...look, name });
        },
      },
    },
    fs: {
      pickFolder: ({ start, title }) => invoke('local_pick_folder', { start, title }),
      list: (root, rel) => invoke('local_list', { root, rel }),
      read: (root, rel, head) => invoke('local_read', { root, rel, head }),
      saveLog: (bytes, name, kind = 'log') =>
        invoke('log_save', bytes, {
          headers: { 'x-name': encodeURIComponent(name), 'x-kind': kind },
        }),
      saveFiles: createSaveFiles({
        saveWithDialog: (packed) => invoke<SaveResult>('files_save_with_dialog', packed),
      }),
    },
    library: {
      scan: (device) => invoke('lib_scan', { device }),
      read: (device, path) => invoke('lib_read', { device, path }),
      readMaps: (device) => invoke('lib_maps', { device }),
      storeMap: (device, id, json) => invoke('lib_store_map', { device, id, json }),
      storeModule: (device, id, bytes) =>
        invoke('lib_store_module', bytes, {
          headers: { 'x-device': encodeURIComponent(device), 'x-id': encodeURIComponent(id) },
        }),
      manifests: () => invoke('lib_manifests'),
      package: (id) => invoke('lib_package', { id }),
      services: (device) => invoke('lib_services', { device }),
    },
    imported: {
      folder: () => invoke('imported_folder'),
      setFolder: (path) => invoke('imported_set_folder', { path }),
      scan: () => invoke('imported_scan'),
      read: (name) => invoke('imported_read', { name }),
      keep: (name, bytes) => invoke('imported_keep', bytes, { headers: { 'x-name': encodeURIComponent(name) } }),
      remove: (name) => invoke('imported_remove', { name }),
    },
    // the Rust side reports the build feature (`repo-modules`): the developer edition
    edition: async () => ({
      kind: (await invoke<{ listsRepoModules: boolean }>('app_edition')).listsRepoModules ? 'developer' : 'user',
    }),
    ports: {
      audio: {
        inputs: () => invoke('remote_audio_inputs'),
        start: (input) => invoke('remote_audio_start', { input }),
        stop: () => invoke('remote_audio_stop'),
        status: () => invoke('remote_audio_status'),
      },
      midiIn: {
        list: () => invoke('midi_inputs'),
        listen: (name) => invoke('midi_listen', { name }),
        close: () => invoke('midi_unlisten'),
        recv: (ms) => invoke('midi_listen_recv', timeout(ms)),
      },
      midi: {
        ports: () => invoke('midi_ports'),
        open: (name) => invoke('midi_open', { name }),
        close: () => invoke('midi_close'),
        send: (message) => invoke('midi_send', message),
        recv: (ms) => invoke('midi_recv', timeout(ms)),
        cancel: () => invoke('midi_cancel'),
      },
      bulk: {
        list: () => invoke('bulk_list'),
        open: (id) => invoke('bulk_open', { id }),
        close: () => invoke('bulk_close'),
        send: (frame) => invoke('bulk_send', frame),
        recv: (ms) => invoke('bulk_recv', timeout(ms)),
        cancel: () => invoke('bulk_cancel'),
        openOutOnly: (id) => invoke('bulk_open_out_only', { id }),
        sendOutOnly: (frame) => invoke('bulk_send_out_only', frame),
        closeOutOnly: () => invoke('bulk_close_out_only'),
      },
    },
    firmware: {
      prepare: (stock, { restore, set }) =>
        invoke('firmware_prepare', stock, {
          headers: { 'x-restore': restore ? '1' : '0', 'x-set': set },
        }),
      save: (bytes, name) => invoke('firmware_save', bytes, { headers: { 'x-name': encodeURIComponent(name) } }),
      systemPackage: () => invoke('system_package'),
      systemPackagePlan: (input) => invoke('system_package_plan', { ...input }),
      identity: (path) => invoke('firmware_identity', { path }),
      patchkitWasm: () => invoke('patchkit_wasm'),
      dkprofWasm: () => invoke('dkprof_wasm'),
      sampleWasm: () => invoke('sample_wasm'),
      toolchainFile: (name) => invoke('toolchain_file', { name }),
      assetStatus: () => invoke('asset_status'),
    },
    emu: {
      setSource: (path) => invoke('emu_set_source', { path }),
      pickSyx: (start) => invoke('emu_pick_syx', { start }),
      sourceInfo: () => invoke('emu_source_info'),
      buildInfo: <T>() => invoke<T>('emu_build_info'),
      launch: () => invoke('emu_launch'),
      inApp: () => isTauri(),
      startup: <T>() => invoke<T>('emu_startup'),
      step: <T>(sessionId: number, budget: number) => invoke<T>('emu_step', { sessionId, budget }),
      tap: <T>(sessionId: number, code: number, hold?: number) => invoke<T>('emu_tap', { sessionId, code, hold }),
      stop: (sessionId) => invoke('emu_stop', { sessionId }),
      audioStatus: <T>(sessionId: number) => invoke<T | null>('emu_audio_status', { sessionId }),
      saveDiagnostics: (name, json) => invoke('emu_save_diagnostics', { name, json }),
      stageSyx: (bytes, name) => invoke('emu_stage_syx', bytes, { headers: { 'x-name': encodeURIComponent(name) } }),
      card: {
        reset: () => invoke('emu_card_reset'),
        stage: (name, bytes) => invoke('emu_card_stage', bytes, { headers: { 'x-name': encodeURIComponent(name) } }),
        load: <T>(name: string | null) => invoke<T>('emu_card_load', { name }),
      },
    },
    shell: {
      openCardFolder: () => invoke('card_open_folder'),
      openRunFolder: (run) => invoke('dsp_run_open_folder', { run }),
      openRepository: () => invoke('app_open_repository'),
      revealPath: (path) => invoke('reveal_path', { path }),
      setAppIcon: (png) => invoke('app_set_icon', png),
    },
  };
}
