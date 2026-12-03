import { firmwarePatchSetLabel } from '@digi/workbench-core/firmware/firmware-image.ts';
import { DkError, fileHashHex, wallClock, type DkInfoFull, type Quick } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import type { EmuLaunch, EmuSource } from '@digi/workbench-core/host/host.ts';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import type { ReloadReport } from '@digi/workbench-core/runtime/reload.ts';
import type { FirmwareInfo, LoadedResume, LoadOptions, RuntimeSnapshot } from '@digi/workbench-core/runtime/runtime.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { createRoot, createSignal, onCleanup } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import { DSP_KEY } from '../src/dsp-core';
import { createEmulatorActions } from '../src/emulator-actions';
import { createEmulatorFirmware, type WorkspaceBoot } from '../src/emulator/firmware';
import { createWorkspace } from '../src/workspace';
import { createWorkspaces } from '../src/workspaces';
import type { SavedWorkspace, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';

const device = registry.runtimeIds[0]!;
const launch: EmuLaunch = { loaded: false, syx: null, runtime: null, card: null };
const snapshot: RuntimeSnapshot = {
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

function file(path: string, modified_ms = 1): EmuSource {
  return { name: path.split('/').at(-1)!, path, bytes: 1024, modified_ms, device };
}

/** A workspace pin: a fresh card has no checkpoint, so the defaults go on it once. */
function pin(overrides: Partial<WorkspaceBoot> = {}): WorkspaceBoot {
  return {
    path: '/tmp/workspace.syx',
    card: '/tmp/mount/card.img',
    runtime: true,
    dsp: false,
    sourceSha256: 'a'.repeat(64),
    fresh: true,
    preserve: async () => {},
    ...overrides,
  };
}

function mountFirmware(
  initial: Record<string, string> = {},
  initialTarget: Target = { kind: 'emulator' },
  systemPackage?: Parameters<typeof createEmulatorFirmware>[0]['systemPackage'],
  extras: Pick<Parameters<typeof createEmulatorFirmware>[0], 'modulesLoaded'> & {
    driver?: ReturnType<NonNullable<Parameters<typeof createEmulatorFirmware>[0]['workspaces']>>;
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
    pause: vi.fn(),
    resume: vi.fn(),
  };
  const callbacks = {
    showSnapshot: vi.fn(),
    releaseHeldKeys: vi.fn(),
    setError: vi.fn(),
    setReloadNote: vi.fn(),
    watchSnapshotError: vi.fn(),
    resetHealth: vi.fn(),
    controllerBusy: () => false,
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
      workspaces: () => extras.driver,
      modulesLoaded: extras.modulesLoaded,
      logWriter,
      ...callbacks,
    });
    return { dispose, setTarget, jobs, installer, ticked, refreshServices, firmware };
  });
  onTestFinished(owner.dispose);
  return { ...owner, callbacks, host, runtime, storage, logWriter };
}

test('a launch file without a workspace driver boots plainly with its card and runtime choice, and the one-time DSP flag wins over the saved preference', async () => {
  const owner = mountFirmware({ [DSP_KEY]: 'on', 'digikit.bootRuntime': 'off' }, { kind: 'midi', port: 'USB' });
  const { firmware, runtime, installer, ticked, jobs, storage, callbacks } = owner;
  runtime.firmwareInfo.mockResolvedValueOnce({ runtime: null, dsp: { enabled: true, flag: false } });
  ticked.mockReturnValue(['test/module']);

  await firmware.applyLaunch({ ...launch, syx: '/tmp/launch.syx', card: '/tmp/card.img', runtime: true });
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(false));

  expect(runtime.loadPath).toHaveBeenCalledExactlyOnceWith('/tmp/launch.syx', {
    dsp: false,
    runtime: true,
    card: '/tmp/card.img',
  });
  expect(callbacks.releaseHeldKeys).toHaveBeenCalledTimes(1);
  // a boot that is no workspace's installs no defaults
  expect(installer.run).not.toHaveBeenCalled();
  expect(firmware.bootDsp()).toBe(false);
  expect(storage.get(DSP_KEY)).toBe('on');
  expect(storage.get('digikit.bootRuntime')).toBe('off');

  firmware.chooseDsp(false);
  firmware.chooseRuntime(true);
  firmware.chooseLoadOnStart(true);
  expect(storage.get(DSP_KEY)).toBe('off');
  expect(storage.get('digikit.bootRuntime')).toBe('on');
  expect(storage.get('digikit.loadOnStart')).toBe('on');
});

test('with a workspace driver the start, Choose file and the Runtime tick go to the workspace, and the tick is no default then', async () => {
  const driver = {
    startup: vi.fn(async () => {}),
    newFromFirmware: vi.fn(async () => true),
    setRuntime: vi.fn(async () => {}),
    setDsp: vi.fn(async () => {}),
    restoreCheckpoint: () => undefined,
    setRestoreCheckpoint: vi.fn(async () => {}),
  };
  const { firmware, runtime, host, storage } = mountFirmware({ 'digikit.loadOnStart': 'on' }, undefined, undefined, {
    driver,
  });
  await firmware.applyLaunch({ ...launch, syx: '/tmp/launch.syx' });
  expect(driver.startup).toHaveBeenCalledExactlyOnceWith({ ...launch, syx: '/tmp/launch.syx' }, true);
  host.replies['emu.pickSyx'] = '/tmp/chosen.syx';
  await firmware.openFirmware();
  expect(driver.newFromFirmware).toHaveBeenCalledExactlyOnceWith({ path: '/tmp/chosen.syx' });
  expect(runtime.loadPath).not.toHaveBeenCalled();

  // with no workspace open the tick is the default of the next one; with one open it is the workspace's, and not a default
  firmware.chooseRuntime(false);
  expect(storage.get('digikit.bootRuntime')).toBe('off');
  expect(await firmware.bootWorkspace(pin({ runtime: true }))).toBe(true);
  expect(firmware.bootRuntime()).toBe(true);
  firmware.chooseRuntime(false);
  expect(driver.setRuntime).toHaveBeenCalledExactlyOnceWith(false);
  expect(storage.get('digikit.bootRuntime')).toBe('off');
  expect(firmware.defaultRuntime()).toBe(false);
  await firmware.setWorkspaceRuntime(false);
  expect(firmware.bootRuntime()).toBe(false);
  expect(runtime.loadPath).toHaveBeenLastCalledWith('/tmp/workspace.syx', expect.objectContaining({ runtime: false }));

  // the DSP tick is the workspace's too: the global preference stays the default of the next workspace
  const before = storage.get(DSP_KEY);
  const defaultDsp = firmware.defaultDsp();
  const tick = !firmware.bootDsp();
  firmware.chooseDsp(tick);
  expect(driver.setDsp).toHaveBeenCalledExactlyOnceWith(tick);
  expect(storage.get(DSP_KEY)).toBe(before);
  await firmware.setWorkspaceDsp(tick);
  expect(firmware.bootDsp()).toBe(tick);
  expect(firmware.defaultDsp()).toBe(defaultDsp);
  expect(runtime.loadPath).toHaveBeenLastCalledWith('/tmp/workspace.syx', expect.objectContaining({ dsp: tick }));
});

test('disposal aborts an in-flight default install on a fresh card and ignores its late completion', async () => {
  const { callbacks, installer, ticked, dispose, firmware, jobs, logWriter, runtime } = mountFirmware();
  ticked.mockReturnValue(['test/module']);
  let finishInstall!: (outcome: Awaited<ReturnType<ModuleInstaller['run']>>) => void;
  installer.run.mockImplementation(() => new Promise((resolve) => (finishInstall = resolve)));
  const checkpoint = vi.fn(async () => {});

  const booted = firmware.bootPath('/tmp/defaults.syx', 'Loaded at', { workspace: pin({ checkpoint }) });
  await vi.waitFor(() => expect(installer.run).toHaveBeenCalledOnce());
  expect(jobs.currentJob()?.label).toBe('Setting up the runtime');
  const installSignal = installer.run.mock.calls[0]?.[1]?.signal;
  expect(installSignal?.aborted).toBe(false);
  const notices = callbacks.setReloadNote.mock.calls.length;
  const entries = logWriter.logInput.mock.calls.length;

  dispose();
  expect(installSignal?.aborted).toBe(true);
  finishInstall({ kind: 'done', ids: ['test/module'], lines: ['late result'] });
  await booted;
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(false));

  expect(runtime.cancelJob).not.toHaveBeenCalled();
  expect(callbacks.setReloadNote).toHaveBeenCalledTimes(notices);
  expect(logWriter.logInput).toHaveBeenCalledTimes(entries);
  expect(checkpoint).not.toHaveBeenCalled();
  expect(callbacks.bumpCardRefresh).toHaveBeenCalledTimes(1);
});

test('a fresh card installs the defaults once and is checkpointed; a used card, and a reload of the fresh one, install none', async () => {
  const { firmware, installer, ticked, runtime } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  installer.run.mockResolvedValue({ kind: 'done', ids: ['test/module'], lines: [] });
  const order: string[] = [];
  installer.run.mockImplementation(async () => {
    order.push('install');
    return { kind: 'done', ids: ['test/module'], lines: [] };
  });
  const checkpoint = vi.fn(async () => void order.push('checkpoint'));

  const fresh = pin({ checkpoint });
  expect(await firmware.bootWorkspace(fresh)).toBe(true);
  expect(order).toEqual(['install', 'checkpoint']);
  expect(fresh.fresh).toBe(false);

  await firmware.reload('Reloaded at');
  expect(installer.run).toHaveBeenCalledOnce();
  expect(checkpoint).toHaveBeenCalledOnce();

  const used = pin({ fresh: false, checkpoint });
  await firmware.bootPath('/tmp/used.syx', 'Loaded at', { workspace: used });
  expect(installer.run).toHaveBeenCalledOnce();
});

test('a failed install leaves the card fresh and unsaved', async () => {
  const { firmware, installer, ticked, runtime } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  installer.run.mockResolvedValue({ kind: 'failed', message: 'no room' });
  const checkpoint = vi.fn(async () => {});
  const fresh = pin({ checkpoint });
  await firmware.bootPath('/tmp/a.syx', 'Loaded at', { workspace: fresh });
  expect(checkpoint).not.toHaveBeenCalled();
  expect(fresh.fresh).toBe(true);
});

test('a used card with a module built for another runtime logs one line naming it once the runtime reports its modules loaded; a fresh card does not look', async () => {
  let reportLoaded!: (
    states: Awaited<ReturnType<NonNullable<Parameters<typeof createEmulatorFirmware>[0]['modulesLoaded']>>>,
  ) => void;
  const modulesLoaded = vi.fn(
    () =>
      new Promise<Awaited<ReturnType<NonNullable<Parameters<typeof createEmulatorFirmware>[0]['modulesLoaded']>>>>(
        (resolve) => (reportLoaded = resolve),
      ),
  );
  const { firmware, logWriter } = mountFirmware({}, undefined, undefined, { modulesLoaded });
  const contractLines = () =>
    logWriter.logInput.mock.calls.map(([e]) => e.text).filter((t) => t.includes('another runtime'));
  await firmware.bootPath('/tmp/a.syx', 'Loaded at', { workspace: pin({ fresh: true }) });
  expect(modulesLoaded).not.toHaveBeenCalled();
  await firmware.bootPath('/tmp/a.syx', 'Loaded at', { workspace: pin({ fresh: false }) });
  // the boot is through but the runtime has not said its modules are loaded: no line yet
  expect(modulesLoaded).toHaveBeenCalledOnce();
  expect(contractLines()).toEqual([]);
  reportLoaded([
    { index: 0, name: 'pluck.dkm', state: 'REFUSED' as const, result: -48, detail: [0, 0] as [number, number] },
    { index: 1, name: 'ok.dkm', state: 'ACTIVE' as const, result: 0, detail: [0, 0] as [number, number] },
  ]);
  await vi.waitFor(() =>
    expect(contractLines()).toEqual([
      'pluck is built for another runtime: Rebuild modules on this card (Transfer, Modules).',
    ]),
  );
});

test('the unsaved workspace follows its source file and module reload; a saved workspace pins its build', async () => {
  const { firmware, host, runtime, callbacks, jobs } = mountFirmware();
  const path = '/tmp/watch.syx';
  host.replies['emu.setSource'] = () => host.replies['emu.sourceInfo'];
  host.replies['emu.sourceInfo'] = file(path);
  const follow = vi.fn(async () => ({ sourceSha256: 'b'.repeat(64) }));
  const slot = pin({ path, fresh: false, follow });
  expect(await firmware.bootWorkspace(slot)).toBe(true);
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);

  // a change of the file reloads it on the same card: the document takes the file, then the workspace boots again
  host.replies['emu.sourceInfo'] = file(path, 2);
  await firmware.pollSource();
  expect(follow).toHaveBeenCalledOnce();
  expect(runtime.loadPath).toHaveBeenCalledTimes(2);
  expect(runtime.loadPath).toHaveBeenLastCalledWith(path, expect.objectContaining({ sourceSha256: 'b'.repeat(64) }));

  // a module reload that boots a new image refreshes the document too; one that swaps modules does not
  runtime.reloadModules.mockResolvedValueOnce({ path: 'swap', ms: 1 });
  await firmware.reloadModules();
  expect(runtime.reloadModules).toHaveBeenCalledTimes(1);
  expect(follow).toHaveBeenCalledOnce();
  runtime.reloadModules.mockResolvedValueOnce({ path: 'boot', seconds: 1 });
  await firmware.reloadModules();
  expect(follow).toHaveBeenCalledTimes(2);

  // a saved workspace pins its build: no watch, no module reload
  await firmware.closeWorkspace();
  const saved = pin({ path, fresh: false });
  expect(await firmware.bootWorkspace(saved)).toBe(true);
  const loads = runtime.loadPath.mock.calls.length;
  host.replies['emu.sourceInfo'] = file(path, 3);
  await firmware.pollSource();
  expect(runtime.loadPath).toHaveBeenCalledTimes(loads);
  callbacks.setError.mockClear();
  await firmware.reloadModules();
  expect(runtime.reloadModules).toHaveBeenCalledTimes(2);
  expect(callbacks.setError).toHaveBeenCalledWith(expect.stringContaining('pinned firmware build'));
  expect(jobs.busy('emulator')).toBe(false);
});

test('the watcher remembers a file change while disabled and reloads for the next changed timestamp', async () => {
  const { firmware, host, runtime, callbacks } = mountFirmware();
  const path = '/tmp/watch.syx';
  host.replies['emu.pickSyx'] = path;
  host.replies['emu.setSource'] = () => host.replies['emu.sourceInfo'];
  host.replies['emu.sourceInfo'] = file(path);
  await firmware.openFirmware();
  await firmware.pollSource();
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);

  firmware.toggleWatching();
  host.replies['emu.sourceInfo'] = file(path, 2);
  await firmware.pollSource();
  firmware.toggleWatching();
  await firmware.pollSource();
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);

  host.replies['emu.sourceInfo'] = file(path, 3);
  await firmware.pollSource();
  await firmware.pollSource();
  expect(runtime.loadPath).toHaveBeenCalledTimes(2);
  expect(firmware.source()?.modified_ms).toBe(3);
  expect(callbacks.setReloadNote).toHaveBeenLastCalledWith(expect.stringMatching(/^Reloaded after a change at /));
});

test('a refused boot keeps the native adapter’s restored session', async () => {
  const { firmware, runtime, callbacks } = mountFirmware();
  await firmware.bootPath('/tmp/working.syx', 'Loaded at');
  runtime.loadPath.mockImplementationOnce(async () => {
    expect(firmware.status()).toBeUndefined();
    firmware.update({ type: 'snapshot', snapshot });
    throw new Error('controller busy');
  });

  await firmware.bootPath('/tmp/refused.syx', 'Loaded at');

  expect(firmware.status()).toBe(snapshot.status);
  expect(firmware.booting()).toBeUndefined();
  expect(callbacks.setError).toHaveBeenLastCalledWith('controller busy');
  expect(callbacks.bumpCardRefresh).toHaveBeenCalledTimes(1);
});

test('module reload clears the emulator inventory, resumes its state and signals a refresh', async () => {
  const { firmware, callbacks, setTarget, logWriter } = mountFirmware();
  firmware.pause();
  expect(firmware.paused()).toBe(true);
  await firmware.reloadModules();
  expect(firmware.paused()).toBe(false);
  expect(callbacks.clearInventory).toHaveBeenCalledTimes(1);
  expect(callbacks.bumpCardRefresh).toHaveBeenCalledTimes(1);
  expect(callbacks.setReloadNote).toHaveBeenLastCalledWith('Reload: nothing changed (4 ms)');
  expect(logWriter.logInput).toHaveBeenCalledWith(expect.objectContaining({ source: 'reload', level: 'info' }));

  setTarget({ kind: 'midi', port: 'USB' });
  await firmware.reloadModules();
  expect(callbacks.clearInventory).toHaveBeenCalledTimes(1);
});

test('disposal ignores a pending source read and clears the delayed card refresh after reset', async () => {
  vi.useFakeTimers();
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const { firmware, callbacks, dispose, host } = mountFirmware();
  await firmware.reset();
  expect(callbacks.bumpCardRefresh).toHaveBeenCalledTimes(1);
  expect(firmware.emulatorGeneration()).toBe(2);

  let finishSource!: (value: EmuSource) => void;
  host.replies['emu.sourceInfo'] = () => new Promise<EmuSource>((resolve) => (finishSource = resolve));
  const reading = firmware.pollSource();
  dispose();
  expect(vi.getTimerCount()).toBe(0);
  finishSource(file('/tmp/late.syx'));
  await reading;
  await vi.advanceTimersByTimeAsync(2500);

  expect(firmware.source()).toBeUndefined();
  expect(callbacks.bumpCardRefresh).toHaveBeenCalledTimes(1);
});

test('the reload action only reaches the shell registered in its own window', () => {
  const first = createEmulatorActions();
  const second = createEmulatorActions();
  const closed = vi.fn();
  const reopened = vi.fn();
  const otherWindow = vi.fn();
  const unregister = first.registerReloadWithRuntime(closed);
  first.reloadWithRuntime();
  expect(closed).toHaveBeenCalledTimes(1);

  const closeAgain = first.registerReloadWithRuntime(reopened);
  second.registerReloadWithRuntime(otherWindow);
  unregister();
  first.reloadWithRuntime();
  closeAgain();
  first.reloadWithRuntime();
  second.reloadWithRuntime();

  expect(closed).toHaveBeenCalledTimes(1);
  expect(reopened).toHaveBeenCalledTimes(1);
  expect(otherWindow).toHaveBeenCalledTimes(1);
});

test.each([
  { imageId: 'fixture', matches: true },
  { imageId: 'different', matches: false },
])(
  'the direct boot verifies the image before package writes and defaults (matches: $matches)',
  async ({ imageId, matches }) => {
    const runtimeVersion = 0x001f00;
    const bytes = Uint8Array.of(1, 2, 3);
    let ready = false;
    const session = {
      clock: wallClock,
      probe: <T>(read: (quick: Quick) => Promise<T>, quick: Quick = true) => read(quick),
      info: vi.fn(
        async () =>
          ({
            port: device,
            runtime: runtimeVersion,
            caps: 1 << CAP.MODULES,
            safe_mode: !ready,
            image_id: 'fixture',
            card_read_only: false,
          }) as DkInfoFull,
      ),
      modules: vi.fn(async () => {
        if (!ready) throw new DkError({ error: 'Package hook unavailable', kind: 'device', status: 'E_PROTO' });
        return [];
      }),
      list: vi.fn(async () => []),
      put: vi.fn(async () => {}),
      verify: vi.fn(async () => fileHashHex(bytes)),
      retry: vi.fn(async () => {}),
      restart: vi.fn(async () => void (ready = true)),
      waitForBoot: vi.fn(async () => {}),
    };
    const plan = vi.fn(async () => ['put', 'verify', 'restart', 'confirm_support'] as const);
    const systemPackage = {
      read: vi.fn(async () => ({ runtime: runtimeVersion, bytes, plan })),
      session: vi.fn(async () => session),
    };
    const { firmware, runtime, installer, ticked, refreshServices, jobs, callbacks } = mountFirmware(
      {},
      { kind: 'midi', port: 'USB' },
      systemPackage,
    );
    runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: true, set: 'emulator', image_id: imageId } });
    ticked.mockReturnValue(['test/module']);
    session.put.mockImplementation(async () => {
      expect(jobs.busy('target')).toBe(true);
      expect(jobs.busy('emulator')).toBe(true);
    });
    await firmware.bootPath('/tmp/stock.syx', 'Loaded at', { workspace: pin() });
    if (!matches) {
      await vi.waitFor(() =>
        expect(callbacks.setReloadNote).toHaveBeenLastCalledWith(
          expect.stringContaining('The target firmware changed.'),
        ),
      );
      expect(session.put).not.toHaveBeenCalled();
      expect(refreshServices).not.toHaveBeenCalled();
      expect(installer.run).not.toHaveBeenCalled();
      return;
    }
    await vi.waitFor(() => expect(installer.run).toHaveBeenCalledOnce());
    expect(runtime.loadPath).toHaveBeenCalledBefore(systemPackage.read);
    expect(session.verify).toHaveBeenCalledBefore(session.restart);
    // the shared Provisioner order: package, services on the emulator's card, defaults
    expect(session.restart).toHaveBeenCalledBefore(refreshServices);
    expect(refreshServices).toHaveBeenCalledBefore(installer.run);
    expect(session.modules).toHaveBeenCalledTimes(2);
  },
);

test('a patched boot without an image id writes no system package', async () => {
  const session = vi.fn(async () => {
    throw new Error('unexpected session');
  });
  const read = vi.fn(async () => ({ runtime: 1, bytes: new Uint8Array(), plan: vi.fn(async () => []) }));
  const { firmware, runtime, installer, ticked, callbacks } = mountFirmware(
    {},
    { kind: 'midi', port: 'USB' },
    { read, session },
  );
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: true, set: 'emulator' } });
  ticked.mockReturnValue(['test/module']);
  // a failed package is a boot that did not load: the callers keep their last-firmware choice
  expect(await firmware.bootPath('/tmp/stock.syx', 'Loaded at')).toBe(false);
  await vi.waitFor(() =>
    expect(callbacks.setReloadNote).toHaveBeenLastCalledWith(expect.stringContaining('reported no image id')),
  );
  expect(session).not.toHaveBeenCalled();
  expect(installer.run).not.toHaveBeenCalled();
});

test('an imported patched emulator image is left alone', async () => {
  const read = vi.fn(async () => {
    throw new Error('unexpected package read');
  });
  const session = vi.fn(async () => {
    throw new Error('unexpected session');
  });
  const { firmware, runtime } = mountFirmware({}, { kind: 'emulator' }, { read, session });
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false } });
  await firmware.bootPath('/tmp/imported.syx', 'Loaded at');
  expect(firmware.status()).toBe(snapshot.status);
  expect(read).not.toHaveBeenCalled();
  expect(session).not.toHaveBeenCalled();
});

test('reset holds the emulator job group until the restart finishes', async () => {
  const { jobs, firmware, runtime } = mountFirmware();
  let finish!: (value: RuntimeSnapshot) => void;
  runtime.restart.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  const reset = firmware.reset();
  expect(jobs.busy('emulator')).toBe(true);
  await firmware.reset();
  expect(runtime.restart).toHaveBeenCalledOnce();
  finish(snapshot);
  await reset;
  expect(jobs.busy('emulator')).toBe(false);
});

test('the active patch set stays available for diagnostics while a Runtime change waits for Reload', async () => {
  const { firmware, runtime, installer } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: true, set: 'emulator', cache_hit: true } });
  await firmware.bootPath('/tmp/stock.syx', 'Loaded at');
  firmware.chooseRuntime(false);

  expect(firmware.runtimePending()).toBe(true);
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('emulator (cached)');
  expect(runtime.loadPath).toHaveBeenCalledOnce();

  runtime.firmwareInfo.mockResolvedValue({ runtime: null });
  await firmware.reload('Reloaded at');
  expect(firmware.runtimePending()).toBe(false);
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('Stock');
  expect(installer.run).not.toHaveBeenCalled();
});

test('requesting Runtime does not relabel a prepatched file or start installs on a no-runtime image', async () => {
  const { firmware, runtime, installer, ticked } = mountFirmware();
  ticked.mockReturnValue(['test/module']);
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: false } });

  await firmware.bootPath('/tmp/emulator.syx', 'Loaded at');
  expect(runtime.loadPath.mock.calls[0]?.[1]?.runtime).toBe(true);
  expect(firmware.runtimePending()).toBe(false);
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('Prepatched · patch set unknown');
  expect(installer.run).not.toHaveBeenCalled();
});

test('a verified flash patch set follows the same image through restart but not a direct reload', async () => {
  const { firmware, runtime } = mountFirmware();
  const prepatched = { imageSha256: 'a'.repeat(64), runtime: { patched: false, has_runtime: true } };
  await firmware.bootPath('/tmp/input.syx', 'Loaded at');
  firmware.refreshAfterFlash({ ...prepatched, flashedRecipe: 'device' });
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('device (flashed)');
  firmware.chooseRuntime(false);
  expect(firmware.runtimePending()).toBe(true);

  runtime.firmwareInfo.mockResolvedValue(prepatched);
  await firmware.reset();
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('device (flashed)');

  await firmware.reload('Reloaded at');
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('Prepatched · patch set unknown');
});

test('a boot with no package to check and no ticked default sets nothing up and refreshes no services', async () => {
  const { firmware, runtime, installer, refreshServices, jobs } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  expect(await firmware.bootPath('/tmp/emulator.syx', 'Loaded at')).toBe(true);
  expect(jobs.busy('emulator')).toBe(false);
  expect(refreshServices).not.toHaveBeenCalled();
  expect(installer.run).not.toHaveBeenCalled();
});

test('a cancel of the setup reaches the service refresh and stops the run before the defaults', async () => {
  const { firmware, runtime, installer, ticked, refreshServices, dispose, jobs } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  let refreshSignal: AbortSignal | undefined;
  refreshServices.mockImplementation(
    (_device, stop) =>
      new Promise<string[]>((_resolve, reject) => {
        refreshSignal = stop;
        stop?.addEventListener('abort', () => reject(stop.reason), { once: true });
      }),
  );
  const booted = firmware.bootPath('/tmp/emulator.syx', 'Loaded at', { workspace: pin() });
  await vi.waitFor(() => expect(refreshSignal).toBeDefined());
  expect(refreshSignal?.aborted).toBe(false);
  dispose();
  expect(refreshSignal?.aborted).toBe(true);
  await booted;
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(false));
  expect(installer.run).not.toHaveBeenCalled();
});

const coupled = (resume: Partial<LoadedResume>): FirmwareInfo => ({
  runtime: {
    patched: true,
    resume: { hit: false, kind: null, token: null, reason: null, main: 'm'.repeat(64), core: 'core', ...resume },
  },
});
const checkpointHit = { hit: true, kind: 'checkpoint', token: 'tok' } as const;
const lines = (logInput: { mock: { calls: unknown[][] } }) =>
  logInput.mock.calls
    .map(([entry]) => (entry as { text?: string }).text)
    .filter((t) => /checkpoint|Cold boot|boot cache/.test(t ?? ''));

test('a workspace open restores its checkpoint by default and the Log says it; the Resume pref off boots and says why', async () => {
  const { firmware, runtime, logWriter, storage } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue(coupled(checkpointHit));
  const facts = {
    resume: {
      overlay: 'c',
      token: 'tok',
      main: 'm'.repeat(64),
      core: 'core',
      savedMs: new Date(2026, 11, 2, 14, 30).getTime(),
    },
  };
  const open = pin({ fresh: false, resume: () => facts });
  expect(firmware.resumeOn()).toBe(true);
  await firmware.bootWorkspace(open);
  expect(runtime.loadPath).toHaveBeenLastCalledWith(
    '/tmp/workspace.syx',
    expect.not.objectContaining({ start: 'cold' }),
  );
  expect(lines(logWriter.logInput)).toEqual(['Resumed from checkpoint (saved 14:30)']);

  firmware.chooseResume(false);
  expect(storage.get('digikit.resumeCheckpoint')).toBe('off');
  await firmware.reload('Reloaded at');
  expect(runtime.loadPath).toHaveBeenLastCalledWith('/tmp/workspace.syx', expect.objectContaining({ start: 'cold' }));
  expect(lines(logWriter.logInput).at(-1)).toBe('Cold boot: resume off');
  firmware.chooseResume(true);
  expect(storage.get('digikit.resumeCheckpoint')).toBe('on');
});

test('a card that named a checkpoint this load did not use drops the document record, and says why', async () => {
  const { firmware, runtime, logWriter } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue(coupled({ token: 'tok', reason: 'evicted' }));
  const dropResume = vi.fn().mockResolvedValue(undefined);
  await firmware.bootWorkspace(pin({ fresh: false, dropResume }));
  expect(lines(logWriter.logInput)).toEqual(['Cold boot: checkpoint evicted']);
  expect(dropResume).toHaveBeenCalledOnce();
  dropResume.mockClear();
  runtime.firmwareInfo.mockResolvedValue(coupled({ reason: 'no-token' }));
  await firmware.reload('Reloaded at');
  expect(dropResume, 'a card with no token has no record to drop').not.toHaveBeenCalled();
});

test('the Resume pref is read from the profile at the start', () => {
  const { firmware } = mountFirmware({ 'digikit.resumeCheckpoint': 'off' });
  expect(firmware.resumeOn()).toBe(false);
});

test('Cold boot boots the open workspace once; the next open restores again', async () => {
  const { firmware, runtime, logWriter } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue(coupled({ reason: 'no-token' }));
  await firmware.coldBoot(); // no workspace open: nothing
  expect(runtime.loadPath).not.toHaveBeenCalled();
  await firmware.bootWorkspace(pin({ fresh: false }));
  runtime.loadPath.mockClear();
  await firmware.coldBoot();
  expect(runtime.loadPath).toHaveBeenCalledExactlyOnceWith(
    '/tmp/workspace.syx',
    expect.objectContaining({ start: 'cold' }),
  );
  expect(lines(logWriter.logInput).at(-1)).toBe('Cold boot: resume off');
  await firmware.reload('Reloaded at');
  expect(runtime.loadPath).toHaveBeenLastCalledWith(
    '/tmp/workspace.syx',
    expect.not.objectContaining({ start: 'cold' }),
  );
  expect(lines(logWriter.logInput).at(-1)).toBe('Cold boot: no checkpoint');
});

test('a load that is no coupled pair says it cannot resume, and a plain boot logs no resume line', async () => {
  const { firmware, runtime, logWriter } = mountFirmware();
  await firmware.bootWorkspace(pin({ fresh: false }));
  expect(lines(logWriter.logInput)).toEqual(['Cold boot: not supported on this device']);
  logWriter.logInput.mockClear();
  runtime.firmwareInfo.mockResolvedValue(coupled(checkpointHit));
  await firmware.bootPath('/tmp/plain.syx', 'Loaded at');
  expect(lines(logWriter.logInput)).toEqual([]);
});

test('a changed source file with a workspace driver and no workspace open starts no plain boot beside the workspace flow', async () => {
  const driver = {
    startup: vi.fn(async () => {}),
    newFromFirmware: vi.fn(async () => true),
    setRuntime: vi.fn(async () => {}),
    setDsp: vi.fn(async () => {}),
    restoreCheckpoint: () => undefined,
    setRestoreCheckpoint: vi.fn(async () => {}),
  };
  const { firmware, host, runtime } = mountFirmware({}, undefined, undefined, { driver });
  const path = '/tmp/watch.syx';
  host.replies['emu.setSource'] = () => host.replies['emu.sourceInfo'];
  host.replies['emu.sourceInfo'] = file(path);
  await firmware.bootPath(path, 'Loaded at');
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);

  host.replies['emu.sourceInfo'] = file(path, 2);
  await firmware.pollSource();
  await firmware.pollSource();
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);
});

test('Choose file issues one load: the watcher reads and reloads nothing while the boot owns the source file', async () => {
  const path = '/tmp/chosen.syx';
  let release!: () => void;
  const gate = new Promise<void>((resolve) => (release = resolve));
  const installed: string[] = [];
  const { firmware, host, runtime, installer, ticked } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  installer.run.mockImplementation(async () => {
    installed.push('install');
    return { kind: 'done', ids: ['test/module'], lines: [] };
  });
  const sourceInfo = vi.fn(() => file(path, 9));
  host.replies['emu.sourceInfo'] = sourceInfo;
  host.replies['emu.setSource'] = async () => {
    await gate;
    return file(path, 1);
  };
  const checkpoint = vi.fn(async () => {});
  const booted = firmware.bootWorkspace(pin({ path, checkpoint }));
  // the 1 s watcher fires while the load is in flight, and again while the defaults go on
  await firmware.pollSource();
  expect(sourceInfo).not.toHaveBeenCalled();
  release();
  await vi.waitFor(() => expect(runtime.loadPath).toHaveBeenCalledTimes(1));
  await firmware.pollSource();
  expect(await booted).toBe(true);
  await firmware.pollSource();

  // the one running boot provisioned the fresh built card, once, and checkpointed it once
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);
  expect(installed).toEqual(['install']);
  expect(checkpoint).toHaveBeenCalledTimes(1);
});

test('one Choose file is one boot: the workspace owner starts it once, with the watcher running, and provisions the fresh built card once', async () => {
  const path = '/tmp/chosen.syx';
  const slot: SavedWorkspace = {
    root: '/state/unsaved',
    document: {
      schema: 'dk.workspace/3',
      name: 'Untitled Workspace',
      id: 'slot',
      device,
      target: 'emulator',
      emulator: {
        firmware: { path, sha256: 'a'.repeat(64), runtime: true, dsp: false, imageSha256: null },
        restoreCheckpoint: true,
        card: { origin: 'built', checkpoint: null },
      },
      attachments: [],
    },
  };
  const checkpointed = {
    ...slot,
    document: {
      ...slot.document,
      emulator: { ...slot.document.emulator!, card: { origin: 'built', checkpoint: 'c1' } },
    },
  } as SavedWorkspace;
  const host = {
    createUnsaved: vi.fn<WorkspaceHost['createUnsaved']>().mockResolvedValue(slot),
    mount: vi.fn<WorkspaceHost['mount']>().mockResolvedValue([slot, '/private/card.img']),
    release: vi.fn<WorkspaceHost['release']>().mockResolvedValue(undefined),
    save: vi.fn<WorkspaceHost['save']>().mockResolvedValue(checkpointed),
    preserve: vi.fn<WorkspaceHost['preserve']>().mockResolvedValue(undefined),
    digest: vi.fn<WorkspaceHost['digest']>().mockResolvedValue('d1'),
    track: vi.fn<WorkspaceHost['track']>().mockResolvedValue(undefined),
    refollow: vi.fn<WorkspaceHost['refollow']>().mockResolvedValue({ sha256: 'f'.repeat(64), device: 'model-a' }),
    discardRecovery: vi.fn<WorkspaceHost['discardRecovery']>().mockResolvedValue(undefined),
    slotRoot: vi.fn<WorkspaceHost['slotRoot']>().mockResolvedValue('/state/unsaved'),
  } as unknown as WorkspaceHost;
  const workspaces = createWorkspaces({ storage: memoryKeyValue(), host });
  let owner!: ReturnType<typeof createWorkspace>;
  const driver = {
    startup: async () => {},
    newFromFirmware: (input: { path: string }) => owner.newFromFirmware(input),
    setRuntime: async () => {},
    setDsp: async () => {},
    restoreCheckpoint: () => owner.restoreCheckpoint(),
    setRestoreCheckpoint: (on: boolean) => owner.setRestoreCheckpoint(on),
  };
  const mounted = mountFirmware({}, undefined, undefined, { driver });
  const { firmware, runtime, installer, ticked } = mounted;
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  installer.run.mockResolvedValue({ kind: 'done', ids: ['test/module'], lines: [] });
  const sourceInfo = vi.fn(() => file(path, 5));
  mounted.host.replies['emu.sourceInfo'] = sourceInfo;
  mounted.host.replies['emu.setSource'] = () => file(path, 1);
  mounted.host.replies['emu.pickSyx'] = path;
  owner = createRoot((dispose) => {
    onTestFinished(dispose);
    return createWorkspace({
      host,
      firmware,
      workspaces,
      jobs: mounted.jobs,
      logJob: () => {},
      announce: () => {},
      pickFirmware: async () => path,
      selectEmulator: async () => {},
      selectTarget: async () => {},
      hardware: { read: async () => ({ model: 'fixture' }) },
      target: { current: () => ({ kind: 'emulator' }) as Target, device: () => undefined },
      confirm: async () => true,
      decide: async () => 'discard',
      slow: async () => 'leave',
      blocked: () => false,
      openCapture: async () => {},
      clearCapture: () => {},
    });
  });
  // the 1 s watcher keeps running through the whole Choose file
  const watcher = setInterval(() => void firmware.pollSource(), 1);
  onTestFinished(() => clearInterval(watcher));

  await firmware.openFirmware();
  await vi.waitFor(() => expect(owner.card()).toBe('/private/card.img'));

  // counted at the controller fake: one load for the Choose file, one install on the fresh built card, one checkpoint
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);
  expect(installer.run).toHaveBeenCalledTimes(1);
  expect(host.save).toHaveBeenCalledTimes(1);
  expect(owner.error()).toBeUndefined();
});

test('a refused load is an error of the workspace start, not a silent success that skips the defaults', async () => {
  const { firmware, runtime, installer, ticked, callbacks } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  runtime.loadPath.mockRejectedValueOnce(new Error('a job is running; wait for it before loading firmware'));
  expect(await firmware.bootWorkspace(pin())).toBe(false);
  expect(callbacks.setError).toHaveBeenLastCalledWith('a job is running; wait for it before loading firmware');
  expect(installer.run).not.toHaveBeenCalled();
});
