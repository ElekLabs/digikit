// The real Host: the only module that imports Tauri's `invoke` (a lint rule keeps it so). Bytes go as the raw request body with the
// small arguments in headers, as the Rust commands take them (`tauri::ipc::Request`); the names and arguments follow the Rust signatures.
import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { SaveResult } from '@digi/module-ui';
import { createSaveFiles } from './save-files';
import { createFirmwareSymbols } from '../firmware-symbols';
import { localStorageKeyValue } from '@digi/workbench-core/storage.ts';
import type { DspQualityProgress } from '@digi/workbench-core/host/dsp-quality.ts';
import { takeCheckRequest, type CheckTakes } from '@digi/workbench-core/host/target-fixture.ts';
import { mountFailure } from './mount-failure';
import {
  readWorkspaceAttachment,
  readWorkspaceDocument,
  readWorkspaceEmulator,
  withWritten,
  type SavedWorkspace,
  type WorkspaceCapture,
  type WorkspaceDocument,
  type WorkspacePersistTarget,
  type WorkspaceResumePair,
  type WorkspaceWritten,
} from '@digi/workbench-core/host/workspace.ts';
import type { EmuRpc, Host, SymbolImageMap, SymbolRelease } from '@digi/workbench-core/host/host.ts';

const migrated = (workspace: SavedWorkspace): SavedWorkspace => ({
  ...workspace,
  document: readWorkspaceDocument(workspace.document),
});
const read = async (pending: Promise<SavedWorkspace>) => migrated(await pending);

/** One persist of `document` (the host checks it and answers the emulator section as committed), as the saved workspace it makes. */
async function persist(
  target: WorkspacePersistTarget,
  root: string,
  card: string | undefined,
  document: WorkspaceDocument,
  capture: WorkspaceCapture,
): Promise<SavedWorkspace> {
  const written = await invoke<WorkspaceWritten>('workspace_persist', {
    input: { root, target, document, capture, card: card ?? null },
  });
  return { root, document: withWritten(document, written) };
}

const timeout = (ms: number) => ({ timeoutMs: Math.max(1, Math.round(ms)) });

export function createTauriHost(): Host {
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
  let workspaceMenuTail = Promise.resolve();
  function setWorkspaceActionsEnabled(enabled: boolean) {
    const result = workspaceMenuTail.then(() => invoke<void>('workspace_set_actions_enabled', { enabled }));
    workspaceMenuTail = result.catch(() => {});
    return result;
  }
  // the check marks of the native View menu, in order: a late older state never replaces a newer one
  let viewChecksTail = Promise.resolve();
  function setViewChecks(checks: Record<string, boolean>) {
    const result = viewChecksTail.then(() => invoke<void>('workspace_set_view_checks', { checks }));
    viewChecksTail = result.catch(() => {});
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
    workspaces: {
      onAction: (receive) => listen<string>('workbench-workspace-action', ({ payload }) => receive(payload)),
      setActionsEnabled: setWorkspaceActionsEnabled,
      setViewChecks,
      // the host holds the quit back until the page says (workspace/quit.rs): the page resets it when it starts, then the acknowledgement,
      // then the decision. A request that comes while the page decides is acknowledged and left to the decision that runs.
      onQuitRequested: async (decide) => {
        await invoke('workspace_quit_listen');
        let deciding = false;
        return listen('workbench-quit-requested', async () => {
          await invoke('workspace_quit_ack');
          if (deciding) return;
          deciding = true;
          try {
            // a failed decision or quit never traps the user: the host's fallback persists the tracked document and exits
            const quit = await decide();
            await invoke('workspace_quit', { confirm: quit });
          } catch {
            await invoke('workspace_quit_fallback').catch(() => {});
          } finally {
            deciding = false;
          }
        });
      },
      pick: (kind, name) => invoke('workspace_pick', { kind, name }),
      open: (file) => read(invoke('workspace_open', { file })),
      create: async (input) => {
        if (input.fork === undefined) return read(invoke('workspace_create', { input }));
        // Save As: the page's document under a new id, written as a new folder that takes the card and the blobs of the original
        if (!input.document) throw new Error('Save As needs the document it copies');
        const { document } = input;
        const written = await invoke<WorkspaceWritten>('workspace_save_as', {
          input: {
            destination: input.destination,
            document,
            capture: input.card ? 'overlay' : 'none',
            card: input.card ?? null,
            from: input.fork,
          },
        });
        return { root: written.root, document: withWritten(document, written) };
      },
      mount: async (root, document, firmware) => {
        try {
          const [workspace, card, pair] = await invoke<[SavedWorkspace, string, WorkspaceResumePair | null]>(
            'workspace_mount',
            { root, document, firmware },
          );
          return [migrated(workspace), card, pair];
        } catch (failure) {
          throw mountFailure(failure);
        }
      },
      release: (card) => invoke('workspace_release', { card }),
      save: (root, card, document, options) =>
        persist('folder', root, card, document, !card ? 'none' : options?.resume === true ? 'snapshot' : 'overlay'),
      copyDspReport: (root, module, source) => invoke('workspace_copy_dsp_report', { root, module, source }),
      preserve: (card) => invoke('workspace_preserve', { card }),
      slotRoot: () => invoke('workspace_slot_root'),
      createUnsaved: (input) => read(invoke('workspace_create_unsaved', { input })),
      digest: (card) => invoke('workspace_card_digest', { card }),
      track: (document, root) => invoke('workspace_track', { document, root }),
      createHardware: (root, name, device, port) =>
        read(invoke('workspace_create_hardware', { root, name, device, port })),
      createUnsavedHardware: (device, port) => read(invoke('workspace_create_unsaved_hardware', { device, port })),
      addEmulator: async (root, firmware, runtime, dsp) =>
        readWorkspaceEmulator(await invoke('workspace_add_emulator', { root, firmware, runtime, dsp })),
      refollow: (root) => invoke('workspace_refollow', { root }),
      attach: async (root, source, target) =>
        readWorkspaceAttachment(await invoke('workspace_attach', { root, source, target })),
      readCapture: (root, path) => invoke('workspace_read_capture', { root, path }),
      readLayout: (root) => invoke('workspace_layout_read', { root }),
      writeLayout: (root, layout) => invoke('workspace_layout_write', { root, layout }),
      onViewAction: (receive) => listen<string>('workbench-view-action', ({ payload }) => receive(payload)),
      openAttachment: (root, path) => invoke('workspace_open_attachment', { root, path }),
      revealFirmware: (root) => invoke('workspace_reveal_firmware', { root }),
      saveRecovery: async (root, card, document) =>
        (await persist('working', root, card, document, card ? 'overlay' : 'none')).document,
      restoreRecovery: async (_root, id) => readWorkspaceDocument(await invoke('workspace_read_working', { id })),
      discardRecovery: (id) => invoke('workspace_discard_working', { id }),
    },
    symbols: createFirmwareSymbols(localStorageKeyValue(), {
      pick: (kind) => invoke<string | null>('symbols_pick', { kind }),
      read: (kind, path) => invoke<SymbolImageMap[]>('symbols_read', { kind, path }),
      releases: () => invoke<SymbolRelease[]>('symbols_releases'),
      catalogFrame,
      openReview: (path, sha256, entry) => invoke<void>('symbols_open_review', { path, sha256, entry }),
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
    dspQuality: {
      listModules: () => invoke('dsp_quality_modules'),
      listReports: (module) => invoke('dsp_quality_reports', { module }),
      listTargetScenarios: (module) => invoke('dsp_target_scenarios', { module }),
      checkTakes,
      targetFixture: {
        prepare: (module, device, options) =>
          invoke('dsp_fixture_prepare', { module, device, projectFlow: options?.projectFlow === true }),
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
          invoke('dsp_fixture_publish_report', new TextEncoder().encode(json), { headers: { 'x-run': run } }),
        publishScreen: (run) => invoke('dsp_fixture_publish_screen', { run }),
        close: (run) => invoke('dsp_fixture_close', { run }),
        release: (run) => invoke('dsp_fixture_release', { run }),
        checkTakes,
      },
      run: (module, onProgress) =>
        invoke('dsp_quality_run', { module, progress: new Channel<DspQualityProgress>(onProgress) }),
    },
    fs: {
      pickFolder: ({ start, title }) => invoke('local_pick_folder', { start, title }),
      list: (root, rel) => invoke('local_list', { root, rel }),
      read: (root, rel, head) => invoke('local_read', { root, rel, head }),
      saveLog: (bytes, name, kind = 'log') =>
        invoke('log_save', bytes, { headers: { 'x-name': encodeURIComponent(name), 'x-kind': kind } }),
      saveFiles: createSaveFiles({
        saveWithDialog: (packed) => invoke<SaveResult>('files_save_with_dialog', packed),
      }),
    },
    library: {
      scan: (device) => invoke('lib_scan', { device }),
      read: (device, path) => invoke('lib_read', { device, path }),
      readMaps: (device) => invoke('lib_maps', { device }),
      storeMap: (device, id, json) => invoke('lib_store_map', { device, id, json }),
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
        invoke('firmware_prepare', stock, { headers: { 'x-restore': restore ? '1' : '0', 'x-set': set } }),
      save: (bytes, name) => invoke('firmware_save', bytes, { headers: { 'x-name': encodeURIComponent(name) } }),
      systemPackage: () => invoke('system_package'),
      systemPackagePlan: (input) => invoke('system_package_plan', { ...input }),
      patchkitWasm: () => invoke('patchkit_wasm'),
      dkprofWasm: () => invoke('dkprof_wasm'),
      sampleWasm: () => invoke('sample_wasm'),
      toolchainFile: (name) => invoke('toolchain_file', { name }),
      assetsBuilding: () => invoke('assets_building'),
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
