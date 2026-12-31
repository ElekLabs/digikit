import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import type { EmuLaunch, EmuSource } from '@digi/workbench-core/host/host.ts';
import { at } from '@digi/workbench-core/testing';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import type { ReloadReport } from '@digi/workbench-core/runtime/reload.ts';
import type {
  ControllerStatus,
  FirmwareInfo,
  LoadOptions,
  RuntimeSnapshot,
} from '@digi/workbench-core/runtime/runtime.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { createRoot, createSignal, onCleanup } from 'solid-js';
import { onTestFinished, vi } from 'vitest';
import { createEmulatorControls, type ControlsWorkspace } from '../../src/emulator/controls';
import { createEmulatorFirmware, type LoadSpec } from '../../src/emulator/firmware';

export const device = at(registry.runtimeIds, 0);
export const launch: EmuLaunch = { loaded: false, syx: null, runtime: null, card: null };
export const snapshot: RuntimeSnapshot = {
  status: {
    device,
    version: '1.0',
    ready: true,
    phase: 'running',
    icount: 8,
    pc: 0,
    error: null,
    frame_revision: 1,
    frame_source: 'guest',
    main_ui_reached: true,
    filesystem_verified: true,
    input_ready: true,
    input_pending: 0,
    input_irqs: 0,
  },
};

export function file(path: string, modified_ms = 1): EmuSource {
  return { name: path.split('/').at(-1)!, path, bytes: 1024, modified_ms, device };
}

/** A workspace load: a card that was never set up gets the defaults once. */
export function pin(overrides: Partial<Omit<LoadSpec, 'workspace'>> & Partial<LoadSpec['workspace']> = {}): LoadSpec {
  const { path, card, runtime, dsp, cold, ...hooks } = overrides;
  return {
    path: path ?? '/tmp/workspace.syx',
    card: card ?? '/tmp/mount/card.img',
    runtime: runtime ?? true,
    dsp: dsp ?? false,
    sourceSha256: 'a'.repeat(64),
    ...(cold && { cold }),
    workspace: { needsSetUp: true, resume: undefined, ...hooks },
  };
}

/** The emulator the launcher loaded: a load of a file with no card, no checkpoint and nothing to add. */
export const plain = (path: string): LoadSpec => ({
  path,
  card: undefined,
  runtime: true,
  dsp: false,
  workspace: { needsSetUp: false, resume: undefined },
});

export function mountFirmware(
  initial: Record<string, string> = {},
  initialTarget: Target = { kind: 'emulator' },
  systemPackage?: Parameters<typeof createEmulatorFirmware>[0]['systemPackage'],
  extras: {
    /** The open workspace the controls act on; none: the ticks are the defaults of the next one. */
    workspace?: ControlsWorkspace;
    /** The card's outdated modules and the compiler; none: the app has none. */
    updateCardFiles?: Parameters<typeof createEmulatorFirmware>[0]['updateCardFiles'];
    /** The native session's stop (the controller's `firmware.stop`). */
    stopSession?: () => Promise<void>;
  } = {},
) {
  const host = createFakeHost({ 'emu.setSource': (path: string) => file(path) });
  const storage = memoryKeyValue(initial);
  const lifetime = new AbortController();
  const runtime = {
    loadPath: vi.fn(async (_path: string, _options?: LoadOptions) => snapshot),
    firmwareInfo: vi.fn(async (): Promise<FirmwareInfo> => ({ runtime: { patched: true } })),
    reloadModules: vi.fn(async (): Promise<ReloadReport> => ({ path: 'none', ms: 4 })),
    restart: vi.fn(async () => snapshot),
    cancelJob: vi.fn(async () => {}),
    /** What the controller runs: it keeps the session of an earlier load unless a test says otherwise. */
    controllerStatus: vi.fn(async (): Promise<ControllerStatus> => ({ firmware: { card: null } })),
    /** The controller's session taken over: the status it reports goes through the firmware like any snapshot (wired below). */
    join: vi.fn(async () => {}),
    pause: vi.fn(),
    resume: vi.fn(),
  };
  const callbacks = {
    showSnapshot: vi.fn(),
    releaseHeldKeys: vi.fn(),
    setError: vi.fn(),
    message: { progress: vi.fn(), confirm: vi.fn(), clear: vi.fn() },
    notices: { post: vi.fn(), clear: vi.fn() },
    watchSnapshotError: vi.fn(),
    resetHealth: vi.fn(),
    setBrowseDevice: vi.fn(),
    clearInventory: vi.fn(),
    bumpCardRefresh: vi.fn(),
  };
  const logWriter = { logEvent: vi.fn(), logInput: vi.fn() };
  const owner = createRoot((dispose) => {
    onCleanup(() => lifetime.abort());
    const [target, setTarget] = createSignal<Target>(initialTarget);
    const [emulatorRuntime, setEmulatorRuntime] = createSignal<'unknown' | 'yes' | 'no'>('unknown');
    const jobs = createJobs();
    const installer = { run: vi.fn<ModuleInstaller['run']>(async () => ({ kind: 'skipped' })) };
    const ticked = vi.fn((_device: string): string[] => []);
    const refreshServices = vi.fn(async (_device: string, _signal?: AbortSignal) => [] as string[]);
    const updateCardFiles = vi.fn(extras.updateCardFiles ?? (async () => [] as string[]));
    const firmware = createEmulatorFirmware({
      emu: host.emu,
      storage,
      runtime: () => runtime,
      signal: lifetime.signal,
      jobs,
      target: { target, emulatorRuntime, setEmulatorRuntime, setEmulatorAvailable: vi.fn() },
      connection: { noteConnection: vi.fn() },
      installer,
      ticked,
      refreshServices,
      systemPackage,
      updateCardFiles,
      stopSession: extras.stopSession,
      logWriter,
      ...callbacks,
    });
    runtime.join.mockImplementation(async () => firmware.update({ type: 'snapshot', snapshot }));
    // what the session's boot step does: load in a job of the emulator, with a run signal of its own; no spec loads the last one again
    let last: LoadSpec | undefined;
    const boot = (spec?: LoadSpec, why = 'Loaded at') => {
      last = spec ?? last!;
      return jobs.runJob(`Loading ${last.path}`, { group: 'emulator' }, (job) =>
        firmware.load(last!, why, { job, signal: new AbortController().signal }),
      );
    };
    const controls = createEmulatorControls({
      firmware,
      workspace: extras.workspace,
      signal: lifetime.signal,
      busy: jobs.busy,
      report: callbacks.setError,
    });
    return { dispose, setTarget, jobs, installer, ticked, refreshServices, updateCardFiles, firmware, controls, boot };
  });
  onTestFinished(owner.dispose);
  return { ...owner, callbacks, host, runtime, storage, logWriter };
}
