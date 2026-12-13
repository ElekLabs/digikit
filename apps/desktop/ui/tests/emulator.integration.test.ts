import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createFakeTransferApp } from '@digi/workbench-core/transfer/fake-app.ts';
import { createRoot } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createEmulatorActions } from '../src/emulator-actions';
import { createEmulatorControls, type ControlsWorkspace } from '../src/emulator/controls';
import { createWorkbenchEmulator } from '../src/emulator/emulator';
import { createLog } from '../src/log';

test('Reload with runtime patches the running stock firmware and makes Transfer available', async () => {
  const file = { name: 'stock.syx', path: '/tmp/stock.syx', modified_ms: 1, bytes: 1024 };
  const device = registry.runtimeIds[0]!;
  const snapshot = { status: { device, version: '1.0', ready: true, error: null } };
  let patched = false;
  const host = createFakeHost({
    'emu.startup': snapshot,
    'emu.step': snapshot,
    'emu.launch': { loaded: true, syx: file.path, card: null, runtime: false },
    'emu.sourceInfo': file,
    'emu.setSource': file,
    'emu.buildInfo': undefined,
    'rpc.call': (method: string, params: { runtime?: boolean }) => {
      if (method === 'status') return { firmware: { runtime: patched ? { patched: true } : null } };
      if (method === 'firmware.load') {
        patched = params.runtime === true;
        return {};
      }
      throw new Error(`Unexpected emulator method: ${method}`);
    },
  });
  const loads = () => host.argsOf('rpc.call').filter(([method]) => method === 'firmware.load');
  const storage = memoryKeyValue({ 'digikit.bootRuntime': 'off' });
  const actions = createEmulatorActions();
  const app = createFakeTransferApp({ storage, env: { extras: { reloadWithRuntime: actions.reloadWithRuntime } } });
  const noop = () => {};
  const { log, logWriter } = createLog(storage, { visible: () => true, shown: () => false, show: noop });

  vi.useFakeTimers();
  const { dispose, firmware, start } = createRoot((dispose) => ({
    dispose,
    ...createWorkbenchEmulator({
      host,
      actions,
      storage,
      jobs: app.jobs,
      target: app.target,
      connection: app.connection,
      installer: { run: async () => ({ kind: 'skipped' as const }) },
      ticked: () => [],
      refreshServices: async () => [],
      logWriter,
      pollAudio: async () => {},
      pollHealth: async () => {},
      showSnapshot: noop,
      releaseHeldKeys: noop,
      setError: noop,
      setReloadNote: noop,
      watchSnapshotError: noop,
      resetHealth: noop,
      setBrowseDevice: app.state.setBrowseDevice,
      clearInventory: app.inventory.clear,
      bumpCardRefresh: noop,
    }),
  }));
  // the session's reload of an emulator no workspace owns: a load of its file with the app's choices, in a job of the emulator
  const workspace = {
    choices: () => undefined,
    restoreCheckpoint: () => undefined,
    startup: async () => {},
    reload: async (why: string) => {
      await app.jobs.runJob('Loading stock.syx', { group: 'emulator' }, (job) =>
        firmware.load(
          {
            path: file.path,
            card: undefined,
            runtime: firmware.defaultRuntime(),
            dsp: false,
            cold: false,
            workspace: {
              needsSetUp: false,
              setUpDone: () => {},
              dropResume: async () => {},
              resume: () => undefined,
              coldNotice: () => {},
              modulesReported: () => {},
            },
          },
          why,
          { job, signal: new AbortController().signal },
        ),
      );
    },
  } as unknown as ControlsWorkspace;
  const controls = createEmulatorControls({
    firmware,
    workspace,
    signal: new AbortController().signal,
    busy: app.jobs.busy,
    report: noop,
  });
  actions.registerReloadWithRuntime(controls.reloadWithRuntime);
  void start({ applyLaunch: controls.applyLaunch, pollSource: controls.pollSource });
  try {
    await vi.advanceTimersByTimeAsync(0);
    expect(firmware.source()?.path).toBe(file.path);
    expect(app.target.emulatorRuntime()).toBe('no');
    expect(app.target.libraryOnly()).toBe(true);
    expect(loads()).toHaveLength(0);

    app.env.extras!.reloadWithRuntime!();
    expect(app.jobs.busy('emulator')).toBe(true);
    await vi.advanceTimersByTimeAsync(0);

    expect(loads().map(([, params]) => params)).toEqual([expect.objectContaining({ syx: file.path, runtime: true })]);
    expect(app.target.emulatorRuntime()).toBe('yes');
    expect(app.target.libraryOnly()).toBe(false);
    expect(app.jobs.busy('emulator')).toBe(false);
    expect(storage.get('digikit.bootRuntime')).toBe('on');
    expect(log.entries()).toContainEqual(
      expect.objectContaining({ text: expect.stringContaining('loaded stock.syx') }),
    );

    dispose();
    app.env.extras!.reloadWithRuntime!();
    await vi.advanceTimersByTimeAsync(2500);
    expect(loads()).toHaveLength(1);
    expect(host.argsOf('emu.stop')).toHaveLength(1);
    expect(vi.getTimerCount()).toBe(0);
  } finally {
    dispose();
    vi.useRealTimers();
  }
});
