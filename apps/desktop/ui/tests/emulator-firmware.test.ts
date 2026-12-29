import { jobReported } from '@digi/workbench-core/jobs/jobs.ts';
import { firmwarePatchSetLabel } from '@digi/workbench-core/firmware/firmware-image.ts';
import { DkError, fileHashHex, wallClock, type DkInfoFull, type Quick } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import type { EmuSource } from '@digi/workbench-core/host/host.ts';
import type { FirmwareInfo, LoadedResume, RuntimeSnapshot } from '@digi/workbench-core/runtime/runtime.ts';
import { expect, onTestFinished, test, vi } from 'vitest';
import { createEmulatorActions } from '../src/emulator/emulator-actions';
import { device, file, mountFirmware, pin, plain, snapshot } from './fixtures/firmware-harness';

test('disposal aborts an in-flight default install on a fresh card and ignores its late completion', async () => {
  const { callbacks, installer, ticked, dispose, jobs, logWriter, runtime, boot } = mountFirmware();
  ticked.mockReturnValue(['test/module']);
  let finishInstall!: (outcome: Awaited<ReturnType<ModuleInstaller['run']>>) => void;
  installer.run.mockImplementation(() => new Promise((resolve) => (finishInstall = resolve)));

  const booted = boot(pin({ path: '/tmp/defaults.syx' }));
  await vi.waitFor(() => expect(installer.run).toHaveBeenCalledOnce());
  expect(jobs.busy('emulator'), 'the setup is inside the boot job').toBe(true);
  const installSignal = installer.run.mock.calls[0]?.[1]?.signal;
  expect(installSignal?.aborted).toBe(false);
  const messages = callbacks.message.confirm.mock.calls.length;
  const entries = logWriter.logInput.mock.calls.length;

  dispose();
  expect(installSignal?.aborted).toBe(true);
  finishInstall({ kind: 'done', ids: ['test/module'], lines: ['late result'] });
  expect(await booted, 'a boot the app ended reports no setup').toMatchObject({ kind: 'cancelled' });
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(false));

  expect(runtime.cancelJob).not.toHaveBeenCalled();
  expect(callbacks.message.confirm).toHaveBeenCalledTimes(messages);
  expect(logWriter.logInput).toHaveBeenCalledTimes(entries);
  expect(callbacks.bumpCardRefresh).toHaveBeenCalledTimes(1);
});

test('a card never set up installs the defaults once and reports it; a set-up card installs none', async () => {
  const { installer, ticked, runtime, boot } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  installer.run.mockResolvedValue({ kind: 'done', ids: ['test/module'], lines: [] });

  expect(await boot(pin())).toMatchObject({ kind: 'running', setup: 'installed' });

  // the card was recorded as set up (a prepared card is too): the next boot installs none
  expect(await boot(pin({ needsSetUp: false }))).toMatchObject({ kind: 'running', setup: 'done' });
  expect(installer.run).toHaveBeenCalledOnce();
});

test('a failed install reports the card as not set up, so it is set up again at its next boot', async () => {
  const { installer, ticked, runtime, boot } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  installer.run.mockResolvedValue({ kind: 'failed', message: 'no room' });
  expect(await boot(pin())).toMatchObject({
    kind: 'running',
    setup: { kind: 'failed', what: 'default modules', reason: 'no room' },
  });
});

test('a changed source file is reported once per changed timestamp, and not while a boot owns the file; module reload takes the follow only when it boots a new image', async () => {
  const { firmware, host, runtime, boot } = mountFirmware();
  const path = '/tmp/watch.syx';
  host.replies['emu.setSource'] = () => host.replies['emu.sourceInfo'];
  host.replies['emu.sourceInfo'] = file(path);
  await boot(pin({ path }));
  expect(await firmware.pollSource()).toBe(false);
  host.replies['emu.sourceInfo'] = file(path, 2);
  expect(await firmware.pollSource()).toBe(true);
  expect(await firmware.pollSource()).toBe(false);

  // a module reload that boots a new image follows the build too; one that swaps modules does not
  const follow = vi.fn(async () => {});
  runtime.reloadModules.mockResolvedValueOnce({ path: 'swap', ms: 1 });
  await firmware.reloadModules(follow);
  expect(follow).not.toHaveBeenCalled();
  runtime.reloadModules.mockResolvedValueOnce({ path: 'boot', seconds: 1 });
  await firmware.reloadModules(follow);
  expect(follow).toHaveBeenCalledOnce();
});

test('the watcher remembers a file change while disabled and reports it', async () => {
  const { firmware, host } = mountFirmware();
  const path = '/tmp/watch.syx';
  host.replies['emu.pickSyx'] = path;
  host.replies['emu.setSource'] = () => host.replies['emu.sourceInfo'];
  host.replies['emu.sourceInfo'] = file(path);
  await firmware.pollSource();
  firmware.toggleWatching();
  host.replies['emu.sourceInfo'] = file(path, 2);
  expect(await firmware.pollSource(), 'the timestamp is remembered, the caller decides').toBe(true);
});

test('a refused boot keeps the native adapter’s restored session', async () => {
  const { firmware, runtime, callbacks, boot } = mountFirmware();
  await boot(plain('/tmp/working.syx'));
  runtime.loadPath.mockImplementationOnce(async () => {
    expect(firmware.status()).toBeUndefined();
    firmware.update({ type: 'snapshot', snapshot });
    throw new Error('controller busy');
  });

  expect(await boot(plain('/tmp/refused.syx'))).toMatchObject({ kind: 'refused', reason: 'controller busy' });

  expect(firmware.status()).toBe(snapshot.status);
  expect(firmware.booting()).toBeUndefined();
  // the refusal is the session's one notice of the start (its `reason`); the emulator's error line does not tell it again
  expect(callbacks.setError).not.toHaveBeenCalledWith('controller busy');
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
  expect(callbacks.message.confirm).toHaveBeenLastCalledWith('Reload: nothing changed (4 ms)');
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
  await firmware.restart();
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
    const { runtime, installer, ticked, refreshServices, jobs, boot } = mountFirmware(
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
    await boot(pin({ path: '/tmp/stock.syx' }));
    if (!matches) {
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

/** A card whose package is that of an older runtime: the first boot is core-only until the package is written and the emulator restarted. */
function outdatedPackage() {
  const runtimeVersion = 0x002000;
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
  return {
    runtimeVersion,
    session,
    systemPackage: {
      read: vi.fn(async () => ({ runtime: runtimeVersion, bytes, plan })),
      session: vi.fn(async () => session),
    },
  };
}

test.each([
  { compilerReady: true, builds: 1, line: 'The restart waited 4.0 s for card modules to compile.' },
  // a compiler that is not built is not waited for: the modules are left for the notice after the boot
  {
    compilerReady: false,
    builds: 0,
    line: 'The module compiler is not built yet: any outdated card modules are left for Update Card Modules.',
  },
])(
  'after a runtime change everything outdated goes on the card before the one restart (compiler ready: $compilerReady)',
  async ({ compilerReady, builds, line }) => {
    const { session, systemPackage, runtimeVersion } = outdatedPackage();
    const replaceStale = vi.fn(async () => ({ replaced: ['a/pluck'], compileSeconds: 4 }));
    const { runtime, refreshServices, logWriter, boot } = mountFirmware({}, { kind: 'emulator' }, systemPackage, {
      cardModules: { compilerReady: () => compilerReady, replaceStale },
    });
    runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: true, set: 'emulator', image_id: 'fixture' } });
    await boot(pin({ path: '/tmp/stock.syx' }));
    expect(session.restart).toHaveBeenCalledOnce();
    expect(runtime.restart).not.toHaveBeenCalled();
    expect(runtime.loadPath).toHaveBeenCalledOnce();
    expect(refreshServices).toHaveBeenCalledOnce();
    // before the package too: an interrupted update leaves the package out of date, so the next boot does it all again
    expect(refreshServices).toHaveBeenCalledBefore(session.put);
    const asked = [device, runtimeVersion, expect.anything(), expect.anything()];
    expect(replaceStale.mock.calls).toEqual([asked].slice(0, builds));
    expect(replaceStale.mock.invocationCallOrder.every((at) => at < refreshServices.mock.invocationCallOrder[0]!)).toBe(
      true,
    );
    expect(logWriter.logInput).toHaveBeenCalledWith(expect.objectContaining({ text: line }));
  },
);

test('a patched boot without an image id writes no system package', async () => {
  const session = vi.fn(async () => {
    throw new Error('unexpected session');
  });
  const read = vi.fn(async () => ({ runtime: 1, bytes: new Uint8Array(), plan: vi.fn(async () => []) }));
  const { runtime, installer, ticked, boot } = mountFirmware({}, { kind: 'midi', port: 'USB' }, { read, session });
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: true, set: 'emulator' } });
  ticked.mockReturnValue(['test/module']);
  // a package that could not be written leaves the emulator running without it, and the result says what and why
  expect(await boot(plain('/tmp/stock.syx'))).toMatchObject({
    kind: 'running',
    setup: {
      kind: 'failed',
      what: 'the system package',
      reason: expect.stringContaining('reported no image id') as string,
    },
  });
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
  const { firmware, runtime, boot } = mountFirmware({}, { kind: 'emulator' }, { read, session });
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false } });
  await boot(plain('/tmp/imported.syx'));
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
  const reset = firmware.restart();
  expect(jobs.busy('emulator')).toBe(true);
  await firmware.restart();
  expect(runtime.restart).toHaveBeenCalledOnce();
  finish(snapshot);
  await reset;
  expect(jobs.busy('emulator')).toBe(false);
});

test('the active patch set stays available for diagnostics while a Runtime change waits for Reload', async () => {
  const { controls, firmware, runtime, installer, boot } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: true, set: 'emulator', cache_hit: true } });
  await boot(plain('/tmp/stock.syx'));
  controls.chooseRuntime(false);

  expect(controls.runtimePending()).toBe(true);
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('emulator (cached)');
  expect(runtime.loadPath).toHaveBeenCalledOnce();

  runtime.firmwareInfo.mockResolvedValue({ runtime: null });
  await boot();
  expect(controls.runtimePending()).toBe(false);
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('Stock');
  expect(installer.run).not.toHaveBeenCalled();
});

test('requesting Runtime does not relabel a prepatched file or start installs on a no-runtime image', async () => {
  const { controls, firmware, runtime, installer, ticked, boot } = mountFirmware();
  ticked.mockReturnValue(['test/module']);
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: false } });

  await boot(plain('/tmp/emulator.syx'));
  expect(runtime.loadPath.mock.calls[0]?.[1]?.runtime).toBe(true);
  expect(controls.runtimePending()).toBe(false);
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('Prepatched · patch set unknown');
  expect(installer.run).not.toHaveBeenCalled();
});

test('a verified flash patch set follows the same image through restart but not a direct reload', async () => {
  const { controls, firmware, runtime, boot } = mountFirmware();
  const prepatched = { imageSha256: 'a'.repeat(64), runtime: { patched: false, has_runtime: true } };
  await boot(plain('/tmp/input.syx'));
  firmware.refreshAfterFlash({ ...prepatched, flashedRecipe: 'device' });
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('device (flashed)');
  controls.chooseRuntime(false);
  expect(controls.runtimePending()).toBe(true);

  runtime.firmwareInfo.mockResolvedValue(prepatched);
  await firmware.restart();
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('device (flashed)');

  await boot();
  expect(firmwarePatchSetLabel(firmware.info()!)).toBe('Prepatched · patch set unknown');
});

test('a boot with no package to check and no ticked default sets nothing up and refreshes no services', async () => {
  const { runtime, installer, refreshServices, jobs, boot } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  expect(await boot(plain('/tmp/emulator.syx'))).toMatchObject({ kind: 'running', setup: 'done' });
  expect(jobs.busy('emulator')).toBe(false);
  expect(refreshServices).not.toHaveBeenCalled();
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

test('a workspace open restores its checkpoint by default and the Log says it; a workspace with it off boots cold and says why', async () => {
  const { controls, runtime, logWriter, boot } = mountFirmware();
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
  const open = pin({ needsSetUp: false, resume: facts });
  expect(controls.resumeOn()).toBe(true);
  await boot(open);
  expect(runtime.loadPath).toHaveBeenLastCalledWith(
    '/tmp/workspace.syx',
    expect.not.objectContaining({ start: 'cold' }),
  );
  expect(lines(logWriter.logInput)).toEqual(['Resumed from checkpoint (saved 14:30)']);

  await boot(pin({ needsSetUp: false, resume: facts, cold: 'restore-off' })); // the document's choice is the target's `cold`
  expect(runtime.loadPath).toHaveBeenLastCalledWith('/tmp/workspace.syx', expect.objectContaining({ start: 'cold' }));
  expect(lines(logWriter.logInput).at(-1)).toBe('Cold boot: restore off');
});

test('a card that named a checkpoint this load did not use is told so in the result, and the Log says why', async () => {
  const { runtime, logWriter, boot } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue(coupled({ token: 'tok', reason: 'evicted' }));
  expect(await boot(pin({ needsSetUp: false }))).toMatchObject({
    kind: 'running',
    outcome: { kind: 'cold', reason: 'checkpoint evicted', dropToken: true },
  });
  expect(lines(logWriter.logInput)).toEqual(['Cold boot: checkpoint evicted']);
  runtime.firmwareInfo.mockResolvedValue(coupled({ reason: 'no-token' }));
  expect(await boot(), 'a card with no token has no record to drop').toMatchObject({
    outcome: { kind: 'cold', dropToken: false },
  });
});

test('the Resume pref is read from the profile at the start', () => {
  const { controls } = mountFirmware({ 'digikit.resumeCheckpoint': 'off' });
  expect(controls.resumeOn()).toBe(false);
});

test('a load that is no coupled pair says it cannot resume', async () => {
  const { logWriter, boot } = mountFirmware();
  await boot(pin({ needsSetUp: false }));
  expect(lines(logWriter.logInput)).toEqual(['Cold boot: not supported on this device']);
});

test('Choose file issues one load: the watcher reads and reloads nothing while the boot owns the source file', async () => {
  const path = '/tmp/chosen.syx';
  let release!: () => void;
  const gate = new Promise<void>((resolve) => (release = resolve));
  const installed: string[] = [];
  const { firmware, host, runtime, installer, ticked, boot } = mountFirmware();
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
  const booted = boot(pin({ path }));
  // the 1 s watcher fires while the load is in flight, and again while the defaults go on
  await firmware.pollSource();
  expect(sourceInfo).not.toHaveBeenCalled();
  release();
  await vi.waitFor(() => expect(runtime.loadPath).toHaveBeenCalledTimes(1));
  await firmware.pollSource();
  expect(await booted).toMatchObject({ kind: 'running', setup: 'installed' });
  await firmware.pollSource();

  // the one running boot provisioned the card that was never set up, once, and reported it once
  expect(runtime.loadPath).toHaveBeenCalledTimes(1);
  expect(installed).toEqual(['install']);
});

test('a refused load is an error of the workspace start, not a silent success that skips the defaults', async () => {
  const { runtime, installer, ticked, callbacks, boot } = mountFirmware();
  runtime.firmwareInfo.mockResolvedValue({ runtime: { patched: false, has_runtime: true } });
  ticked.mockReturnValue(['test/module']);
  runtime.loadPath.mockRejectedValueOnce(new Error('a job is running; wait for it before loading firmware'));
  expect(await boot(pin())).toMatchObject({ kind: 'refused' });
  expect(callbacks.notices.post).not.toHaveBeenCalled();
  expect(installer.run).not.toHaveBeenCalled();
});

/** A load with a run signal the test owns, in a job of the emulator. */
const stoppable = (mounted: ReturnType<typeof mountFirmware>, spec = pin()) => {
  const stop = new AbortController();
  const done = mounted.jobs.runJob('Loading', { group: 'emulator' }, (job) =>
    mounted.firmware.load(spec, 'Loaded at', { job, signal: stop.signal }),
  );
  return { stop, done };
};

test('a stop after the load request reaches the controller, which cancels its job: the load ends cancelled with nothing started', async () => {
  const mounted = mountFirmware();
  const { runtime } = mounted;
  runtime.loadPath.mockImplementationOnce(
    () =>
      new Promise((_resolve, reject) =>
        runtime.cancelJob.mockImplementationOnce(async () =>
          reject(Object.assign(new Error('cancelled'), { kind: 'cancelled' })),
        ),
      ),
  );
  const { stop, done } = stoppable(mounted);
  await vi.waitFor(() => expect(runtime.loadPath).toHaveBeenCalledOnce());
  stop.abort();
  expect(await done).toEqual({ kind: 'cancelled', started: false });
  expect(runtime.cancelJob).toHaveBeenCalledOnce();
  expect(mounted.firmware.booting()).toBeUndefined();
});

test('a stop that arrives once the controller has loaded the image ends cancelled and started: the emulator runs it and the caller lets it go', async () => {
  const mounted = mountFirmware();
  const { runtime } = mounted;
  let finish!: (value: RuntimeSnapshot) => void;
  runtime.loadPath.mockImplementationOnce(() => new Promise((resolve) => (finish = resolve)));
  const { stop, done } = stoppable(mounted);
  await vi.waitFor(() => expect(runtime.loadPath).toHaveBeenCalledOnce());
  stop.abort();
  finish(snapshot);
  expect(await done).toEqual({ kind: 'cancelled', started: true });
  expect(mounted.firmware.status(), 'the snapshot is applied, so the emulator is known to run').toBe(snapshot.status);
});

test('a stop of the setup reaches the service refresh: the load ends cancelled and started, before the defaults', async () => {
  const mounted = mountFirmware();
  const { runtime, installer, ticked, refreshServices } = mounted;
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
  const { stop, done } = stoppable(mounted);
  await vi.waitFor(() => expect(refreshSignal).toBeDefined());
  expect(refreshSignal?.aborted).toBe(false);
  stop.abort();
  expect(refreshSignal?.aborted).toBe(true);
  expect(await done).toMatchObject({ kind: 'cancelled', started: true });
  expect(mounted.jobs.busy('emulator')).toBe(false);
  expect(installer.run).not.toHaveBeenCalled();
});

test('a stop before anything is issued loads nothing', async () => {
  const mounted = mountFirmware();
  const { stop, done } = stoppable(mounted);
  stop.abort();
  expect(await done).toEqual({ kind: 'cancelled', started: false });
  expect(mounted.runtime.loadPath).not.toHaveBeenCalled();
});

const cancelledLoad = () => Object.assign(new Error('cancelled'), { kind: 'cancelled' });

test.each([
  ['a refused load the controller restored the previous session after', true, 'refused'],
  ['a refused load that left the controller with nothing', false, 'refused'],
  ['a cancelled load the controller left running what it ran before', true, 'cancelled'],
  ['a cancelled load that left the controller with nothing', false, 'cancelled'],
] as const)('%s: the run state is what the controller runs', async (_name, controllerRuns, kind) => {
  const { firmware, runtime, boot } = mountFirmware();
  await boot(plain('/tmp/working.syx'));
  expect(firmware.emulatorLoaded()).toBe(true);
  runtime.controllerStatus.mockResolvedValue({ firmware: controllerRuns ? { card: '/card.img' } : null });
  runtime.loadPath.mockImplementationOnce(async () => {
    expect(firmware.emulatorLoaded(), 'a load under way is not a running emulator').toBe(false);
    throw kind === 'cancelled' ? cancelledLoad() : new Error('controller busy');
  });

  await boot(plain('/tmp/second.syx'));

  expect(firmware.emulatorLoaded()).toBe(controllerRuns);
  expect(firmware.status() !== undefined, 'the image report and the run are one value').toBe(controllerRuns);
});

test('a load that cannot read the controller leaves the run state as it was, and logs why', async () => {
  const { firmware, runtime, boot, logWriter } = mountFirmware();
  await boot(plain('/tmp/working.syx'));
  runtime.controllerStatus.mockRejectedValue(new Error('no daemon'));
  runtime.loadPath.mockRejectedValueOnce(new Error('controller busy'));
  await boot(plain('/tmp/second.syx'));
  expect(firmware.emulatorLoaded()).toBe(true);
  expect(logWriter.logInput).toHaveBeenCalledWith(
    expect.objectContaining({
      source: 'emulator',
      level: 'error',
      text: expect.stringContaining('no daemon') as string,
    }),
  );
});

test('a first load cancelled after the controller loaded the image: the emulator runs it, with its status', async () => {
  const { firmware, runtime, boot } = mountFirmware();
  runtime.controllerStatus.mockResolvedValue({ firmware: { card: '/card.img' } });
  runtime.loadPath.mockRejectedValueOnce(cancelledLoad());

  expect(await boot(plain('/tmp/first.syx'))).toMatchObject({ kind: 'cancelled' });

  expect(firmware.emulatorLoaded()).toBe(true);
  expect(firmware.status()).toBe(snapshot.status);
});

test('a stop that throws leaves the emulator running when the controller still runs it', async () => {
  const stopSession = vi.fn().mockRejectedValueOnce(new Error('stop refused'));
  const { firmware, boot } = mountFirmware({}, { kind: 'emulator' }, undefined, { stopSession });
  await boot(plain('/tmp/working.syx'));

  await expect(firmware.stop()).rejects.toThrow('stop refused');
  expect(firmware.emulatorLoaded()).toBe(true);
  expect(firmware.status()).toBe(snapshot.status);

  // the stop is safe to repeat
  await firmware.stop();
  expect(firmware.emulatorLoaded()).toBe(false);
});

test('a stop that throws after the controller stopped leaves the emulator stopped', async () => {
  const stopSession = vi.fn().mockRejectedValueOnce(new Error('late failure'));
  const { firmware, runtime, boot } = mountFirmware({}, { kind: 'emulator' }, undefined, { stopSession });
  await boot(plain('/tmp/working.syx'));
  runtime.controllerStatus.mockResolvedValue({ firmware: null });
  await expect(firmware.stop()).rejects.toThrow('late failure');
  expect(firmware.emulatorLoaded()).toBe(false);
});

test('a module reload that fails is a notice, not a status line; the next reload ends it', async () => {
  const { firmware, runtime, callbacks } = mountFirmware();
  runtime.reloadModules.mockRejectedValueOnce(new Error('build failed'));
  await firmware.reloadModules();
  expect(callbacks.notices.post).toHaveBeenCalledWith(
    expect.objectContaining({ key: 'module-reload', tone: 'error' }),
    expect.any(Error),
  );
  expect(callbacks.message.confirm).not.toHaveBeenCalled();
  await firmware.reloadModules();
  expect(callbacks.notices.clear).toHaveBeenCalledWith('module-reload');
});

test('a restart that fails is one Log line: the notice carries the cause, already reported', async () => {
  const { firmware, runtime, callbacks, logWriter } = mountFirmware();
  const failure = new Error('no restart');
  runtime.restart.mockRejectedValueOnce(failure);
  await firmware.restart();
  expect(logWriter.logInput).toHaveBeenCalledWith(expect.objectContaining({ level: 'error', source: 'reset' }));
  expect(
    logWriter.logInput.mock.calls.filter(([entry]) => (entry as { level: string }).level === 'error'),
  ).toHaveLength(1);
  expect(callbacks.setError).toHaveBeenCalledWith('no restart', failure);
  expect(jobReported(failure)).toBe(true);
});

test.each([
  ['the caller recovers from', true, 0],
  ['no one recovers from', false, 1],
])('a changed patched image that %s writes %s error entries', async (_name, retriesUnpinned, errors) => {
  const { runtime, logWriter, boot } = mountFirmware();
  const reason = 'the patched image differs from the saved session';
  runtime.loadPath.mockRejectedValueOnce(new Error(reason));

  expect(await boot({ ...pin(), retriesUnpinned })).toMatchObject({ kind: 'refused', reason });

  expect(
    logWriter.logInput.mock.calls.filter(([entry]) => (entry as { level?: string }).level === 'error'),
  ).toHaveLength(errors);
  expect(runtime.loadPath.mock.calls[0]![1]?.recovers?.(new Error(reason)) ?? false).toBe(retriesUnpinned);
});
