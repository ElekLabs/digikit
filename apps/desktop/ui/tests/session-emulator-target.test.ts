// The emulator target on a fake host and a fake firmware load: the one owner of the emulator session. Its boot reads the document at each load, so a first
// boot, a Reload and a Cold Boot are one call with other choices; a stop signal is honoured at its entry; a refused load is an error the run logs once.
import { emulatorOf, type SavedWorkspace, type WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import { describe, expect, test, vi } from 'vitest';
import type { ModuleState } from '@digi/dk-session';
import type { LoadResult, LoadSpec } from '../src/emulator/firmware';
import { STALE_CODES } from '@digi/workbench-core/modules/stale-modules.ts';
import { ranCard } from './fixtures/session-harness';
import { createEmulatorTarget } from '../src/session/target/emulator';
import type { NativeDeps } from '../src/session/target/takeover';
import type { ControllerStatus } from '@digi/workbench-core/runtime/runtime.ts';
import { createWorkspaceDocument } from '../src/workspace/workspace-document';
import { StartRefused } from '../src/workspace/workspace-failure';

const STALE = 'loading fw.syx failed: the patched image differs from the saved session';

function workspace(patch: Partial<NonNullable<WorkspaceDocument['emulator']>> = {}): SavedWorkspace {
  return {
    root: '/workspaces/demo',
    document: {
      schema: 'dk.workspace/3',
      name: 'Demo',
      id: 'fixture',
      device: 'fixture',
      target: 'emulator',
      emulator: {
        firmware: { path: '/fw.syx', sha256: 'a'.repeat(64), runtime: true, dsp: false, imageSha256: null },
        restoreCheckpoint: true,
        card: { origin: 'built', checkpoint: null },
        ...patch,
      },
    },
  };
}

function setup(open: SavedWorkspace = workspace(), options: { slot?: boolean; compilerReady?: boolean } = {}) {
  /** The running boot: `ready` ends the wait for FW_READY. */
  const boot = { ready: () => {}, fault: false, retryFails: false };
  const order: string[] = [];
  const session = {
    info: vi.fn(async () => ({ fault_found: boot.fault })),
    retry: vi.fn(async () => {
      order.push('retry');
      if (boot.retryFails) throw new Error('E_STATE');
    }),
  };
  const runtime = {
    modulesLoaded: vi.fn(() => new Promise<ModuleState[]>(() => {})),
    firmwareReady: vi.fn(() => new Promise<ModuleState[]>((resolve) => (boot.ready = () => resolve([])))),
    loadStates: vi.fn(async (): Promise<ModuleState[]> => []),
    session: async () => session as never,
    debug: () => {},
  };
  /** What the controller reports: a boot another page started, or the card it runs. */
  const native = {
    status: vi.fn<NativeDeps['status']>(async () => undefined),
    cancel: vi.fn<NativeDeps['cancel']>(async () => {}),
    join: vi.fn<NativeDeps['join']>(async () => {}),
    next: vi.fn<NativeDeps['next']>(async () => {}),
  };
  /** Whether the emulator runs: the controller's load starts it, a stop ends it, and the host refuses the release of a card it runs. */
  const emulator = { running: false };
  const host = {
    mount: vi.fn().mockResolvedValue({ card: '/private/card.img', firmwarePath: '/fw.syx' }),
    release: vi.fn(async (_card: string) => {
      if (emulator.running) throw new Error('The card is held by the running emulator.');
    }),
    cardOwner: vi.fn().mockResolvedValue(null),
    resumePair: vi.fn().mockResolvedValue(null),
    digest: vi.fn().mockResolvedValue('d1'),
    preserve: vi.fn().mockResolvedValue(undefined),
    refollow: vi.fn().mockResolvedValue({ sha256: 'f'.repeat(64), device: 'fixture' }),
  };
  type Load = (spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }) => Promise<LoadResult>;
  const load = vi.fn<Load>(async () => ranCard());
  const takeOver = vi.fn<Load>(async () => ranCard());
  /** What a load leaves running: the image it booted (a stop after the controller loaded it included). A test that ends a load another way says what runs. */
  const booting =
    (start: typeof load): Load =>
    async (...args) => {
      const result = await start(...args);
      if (result.kind === 'running' || (result.kind === 'cancelled' && result.started)) emulator.running = true;
      return result;
    };
  const firmware = {
    load: booting(load),
    takeOver: booting(takeOver),
    reloadModules: vi.fn<(follow?: () => Promise<void>) => Promise<void>>().mockResolvedValue(undefined),
    stop: vi.fn(async () => void (emulator.running = false)),
    closeWorkspace: vi.fn(async () => {
      order.push('stop');
      emulator.running = false;
    }),
    /** What the run state reports: the emulator is loaded while it runs. */
    emulatorLoaded: vi.fn(() => emulator.running),
  };
  const cardModules = {
    rows: vi.fn().mockResolvedValue([]),
    compilerReady: () => options.compilerReady ?? false,
    compile: vi.fn().mockResolvedValue([]),
    update: vi.fn(),
  };
  const document = createWorkspaceDocument();
  document.open(open);
  const booted = vi.fn();
  const log = vi.fn();
  const coldNotice = vi.fn();
  const clearCapture = vi.fn();
  const select = vi.fn().mockResolvedValue(undefined);
  const target = createEmulatorTarget({
    host,
    document,
    workspaces: { isSlot: () => options.slot ?? false },
    appTarget: () => ({ kind: 'emulator' }),
    select,
    firmware,
    booted,
    runtime,
    native,
    cardModules,
    log,
    app: () => ({ path: '/launched.syx', runtime: false, dsp: false }),
    coldNotice,
    clearCapture,
  });
  const job = { id: 1, progress: vi.fn(), note: vi.fn() } as unknown as JobHandle;
  const run = { job, notice: vi.fn() };
  /** Mount and boot the card, as the Start steps do. */
  const started = async () => {
    await target.mountCard();
    await target.boot('Started at', new AbortController().signal, run);
  };
  return {
    native,
    emulator,
    boot,
    order,
    session,
    target,
    host,
    firmware,
    select,
    load,
    takeOver,
    document,
    booted,
    coldNotice,
    runtime,
    cardModules,
    clearCapture,
    job,
    run,
    started,
    log,
  };
}

const signal = () => new AbortController().signal;
const spec = (made: ReturnType<typeof setup>, call = 0) => made.load.mock.calls[call]![0];

test('a mounted card is held while it starts, loads what the document says, and is the workspace card once the emulator runs on it', async () => {
  const made = setup();
  const { target, host } = made;
  expect(target.mount()).toBeUndefined();
  await target.mountCard();
  expect(host.mount).toHaveBeenCalledExactlyOnceWith('/workspaces/demo', workspace().document, undefined);
  expect(target.starting()).toBe(true);
  expect(target.held()).toBe('/private/card.img');
  expect(target.mount(), 'not the workspace card until it runs').toBeUndefined();
  await target.boot('Started at', signal(), made.run);
  expect(made.load).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ path: '/fw.syx', card: '/private/card.img', runtime: true, dsp: false }),
    'Started at',
    { job: made.job, signal: expect.any(AbortSignal) },
  );
  expect(target.starting()).toBe(false);
  expect(target.mount()).toBe('/private/card.img');
  expect(made.run.notice).toHaveBeenCalledWith('Card mounted.');
  // what changed is judged against the card as it started until a checkpoint exists
  expect(await target.change()).toBeUndefined();
  host.digest.mockResolvedValue('d2');
  expect(await target.change()).toBe('d2');
});

describe('what a load is given, read from the document at that boot', () => {
  const resume = { overlay: 'c'.repeat(64), token: 't'.repeat(32), main: 'm'.repeat(64), core: 'core', savedMs: 1 };
  const card = (patch: object) => workspace({ card: { origin: 'built', checkpoint: null, ...patch } });
  test.each([
    ['a new card is not set up', workspace(), true, undefined],
    [
      'an existing card that never was is not set up, though it has a checkpoint',
      card({ checkpoint: 'c'.repeat(64) }),
      true,
      undefined,
    ],
    ['a set-up card is not set up again', card({ checkpoint: 'c'.repeat(64), setUp: true }), false, undefined],
    [
      "an imported card is the user's: it gets no setup",
      workspace({ card: { origin: 'imported', baseSha256: 'b'.repeat(64), checkpoint: null } }),
      false,
      undefined,
    ],
    [
      'a workspace that does not restore its checkpoint boots cold',
      workspace({ restoreCheckpoint: false }),
      true,
      'restore-off',
    ],
  ])('%s', async (_name, open, needsSetUp, cold) => {
    const made = setup(open);
    await made.started();
    expect(spec(made).cold).toBe(cold);
    expect(spec(made).workspace).toMatchObject({ needsSetUp });
  });

  test("a load that installed the defaults is recorded as the card's setup: a machine field, no edit of the user's", async () => {
    const made = setup(workspace({ card: { origin: 'built', checkpoint: null } }));
    made.load.mockResolvedValueOnce(ranCard({ installed: true }));
    await made.started();
    expect(made.document.current()?.emulator?.card.setUp).toBe(true);
    expect(made.document.changed(), 'a fact about the card, written with the next save').toBe(false);
  });

  test('a card the load did not set up is not recorded, and a prepared card (set up at its creation) is not set up again', async () => {
    const plain = setup();
    await plain.started();
    expect(plain.document.current()?.emulator?.card.setUp).toBeUndefined();
    const prepared = setup(workspace({ card: { origin: 'built', checkpoint: null, setUp: true } }));
    await prepared.started();
    expect(spec(prepared).workspace.needsSetUp).toBe(false);
  });

  test('the resume record is read at the spec, and a checkpoint the load did not use is dropped by the owner, who tells the cold start', async () => {
    const made = setup(workspace({ card: { origin: 'built', checkpoint: 'c'.repeat(64) }, resume }));
    made.load.mockResolvedValueOnce({
      kind: 'running',
      outcome: { kind: 'cold', reason: 'firmware changed', dropToken: true },
      setup: 'done',
    });
    await made.started();
    expect(spec(made).workspace.resume?.resume?.token).toBe('t'.repeat(32));
    expect(made.document.current()?.emulator?.resume).toBeUndefined();
    expect(made.coldNotice).toHaveBeenCalledWith({ text: 'Started cold: firmware changed since the checkpoint.' });
  });

  test.each([
    ['refused', { kind: 'refused', reason: undefined }],
    ['stopped', { kind: 'cancelled', started: true }],
  ] as const)(
    'a cold boot that ended %s after it ran still drops the stale checkpoint and tells the cold start',
    async (_name, end) => {
      const made = setup(workspace({ card: { origin: 'built', checkpoint: 'c'.repeat(64) }, resume }));
      made.load.mockResolvedValueOnce({
        ...end,
        outcome: { kind: 'cold', reason: 'firmware changed', dropToken: true },
      });
      await made.started().catch(() => {});
      expect(made.document.current()?.emulator?.resume).toBeUndefined();
      expect(made.coldNotice).toHaveBeenCalledWith({ text: 'Started cold: firmware changed since the checkpoint.' });
    },
  );

  test.each([
    ['a cold boot', false, 1],
    ['a resume of the checkpoint', true, 0],
  ])('%s raises the booted event once the card runs, or not', async (_name, resumed, raised) => {
    const made = setup();
    made.load.mockResolvedValueOnce(ranCard({ resumed }));
    await made.started();
    expect(made.booted).toHaveBeenCalledTimes(raised);
  });
});

describe("the runtime's verdict on the modules of a boot, as an event the target reads", () => {
  const refused: ModuleState[] = [
    { index: 0, name: 'a-pluck.dkm', state: 'REFUSED', result: STALE_CODES[0]!, detail: [0, 0] },
  ];
  const row = { id: 'a/pluck', card_path: 'modules/machine/a-pluck.dkm' } as never;
  const used = (how: Parameters<typeof setup>[1] = {}) =>
    setup(workspace({ card: { origin: 'built', checkpoint: null, setUp: true } }), how);

  test('the stale modules are compiled once the card booted and the compiler is built, and the build ends with the card', async () => {
    const made = used({ compilerReady: true });
    made.runtime.modulesLoaded.mockResolvedValue(refused);
    made.cardModules.rows.mockResolvedValue([row]);
    let given: AbortSignal | undefined;
    made.cardModules.compile.mockImplementation((_device: string, _ids: string[], stop: AbortSignal) => {
      given = stop;
      return new Promise<string[]>(() => {});
    });
    await made.started();
    await vi.waitFor(() => expect(made.cardModules.compile).toHaveBeenCalledOnce());
    expect(made.cardModules.compile.mock.calls[0]![1]).toEqual(['a/pluck']);
    expect(made.cardModules.update, 'nothing is installed').not.toHaveBeenCalled();
    await made.target.detach();
    expect(given!.aborted).toBe(true);
  });

  test('a build ahead that fails is one Log line; without a compiler nothing is built', async () => {
    const without = used();
    without.runtime.modulesLoaded.mockResolvedValue(refused);
    without.cardModules.rows.mockResolvedValue([row]);
    await without.started();
    await vi.waitFor(() => expect(without.target.facts().staleModules.update).toEqual(['a/pluck']));
    expect(without.cardModules.compile).not.toHaveBeenCalled();

    const made = used({ compilerReady: true });
    made.runtime.modulesLoaded.mockResolvedValue(refused);
    made.cardModules.rows.mockResolvedValue([row]);
    made.cardModules.compile.mockRejectedValue(new Error('no toolchain'));
    await made.started();
    await vi.waitFor(() => expect(made.log).toHaveBeenCalledOnce());
    expect(made.log.mock.calls[0]![0]).toMatchObject({ level: 'warn', detail: 'no toolchain' });
  });

  test('a used or prepared card (set up) reads the codes when the runtime says its modules are loaded: a service it refused shows as stale, the repair path of Update Card Modules', async () => {
    const made = used();
    made.runtime.modulesLoaded.mockResolvedValue(refused);
    made.cardModules.rows.mockResolvedValue([row]);
    await made.started();
    await vi.waitFor(() => expect(made.target.facts().staleModules).toEqual({ update: ['a/pluck'], noSource: [] }));
    expect(made.runtime.loadStates).not.toHaveBeenCalled();
  });

  test('a resume has no module-load event to wait for: the codes are read at once', async () => {
    const made = used();
    made.load.mockResolvedValueOnce(ranCard({ resumed: true }));
    made.runtime.loadStates.mockResolvedValue(refused);
    made.cardModules.rows.mockResolvedValue([row]);
    await made.started();
    await vi.waitFor(() => expect(made.target.facts().staleModules.update).toEqual(['a/pluck']));
  });

  test('a card that is not set up yet is not read: its defaults were just installed', async () => {
    const made = setup();
    made.runtime.modulesLoaded.mockResolvedValue(refused);
    await made.started();
    expect(made.cardModules.rows).not.toHaveBeenCalled();
    expect(made.target.facts().staleModules).toEqual({ update: [], noSource: [] });
  });
});

describe('a start that is stopped or refused', () => {
  test.each([
    ['a signal aborted before the load loads nothing', true],
    ['a stop before the controller loaded anything', false],
  ])('%s: the card is let go and the emulator is left alone', async (_name, early) => {
    const made = setup();
    made.load.mockResolvedValue({ kind: 'cancelled', started: false });
    await made.target.mountCard();
    const abort = new AbortController();
    if (early) abort.abort();
    expect(await made.target.boot('Started at', abort.signal, made.run)).toEqual({ kind: 'cancelled' });
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
    expect(made.load).toHaveBeenCalledTimes(early ? 0 : 1);
    expect(made.firmware.stop).not.toHaveBeenCalled();
    expect(made.target.starting()).toBe(false);
    expect(made.target.mount()).toBeUndefined();
  });

  test('a stop after the controller loaded the image (while the defaults are installed, say) stops the emulator and lets the card go: the target ends stopped', async () => {
    const made = setup();
    const abort = new AbortController();
    // the emulator runs the image when the run is stopped: the load reports it
    made.load.mockImplementation(async (_spec, _why, run) => {
      abort.abort();
      expect(run.signal.aborted).toBe(true);
      return { kind: 'cancelled', started: true };
    });
    await made.target.mountCard();
    expect(await made.target.boot('Started at', abort.signal, made.run)).toEqual({ kind: 'cancelled' });
    expect(made.firmware.stop).toHaveBeenCalledOnce();
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
    expect(made.target.mount()).toBeUndefined();
    expect(made.target.facts()).toMatchObject({ active: false, booting: false });
  });

  test.each([
    ['refused after it booted', async () => ({ kind: 'refused', reason: 'late' }) as const],
    [
      'thrown after it booted',
      async () => {
        throw new Error('late');
      },
    ],
  ])(
    'a load %s stops the emulator it loaded, then lets the card go (the host refuses a card an emulator runs)',
    async (_name, end) => {
      const made = setup();
      made.load.mockImplementation(async () => {
        made.emulator.running = true;
        return end();
      });
      await made.target.mountCard();
      await expect(made.target.boot('Started at', signal(), made.run)).rejects.toThrow();
      expect(made.firmware.stop).toHaveBeenCalledOnce();
      expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
      expect(made.target.mount()).toBeUndefined();
      expect(made.target.facts().lifecycle).toBe('stopped');
    },
  );

  test('a first boot whose stop fails leaves the emulator running with its card held', async () => {
    const made = setup();
    made.load.mockResolvedValue({ kind: 'cancelled', started: true });
    made.firmware.stop.mockRejectedValueOnce(new Error('stuck'));
    await made.target.mountCard();
    await expect(made.target.boot('Started at', signal(), made.run)).rejects.toThrow('stuck');
    expect(made.target.mount()).toBe('/private/card.img');
    expect(made.host.release).not.toHaveBeenCalled();
    expect(made.target.facts().lifecycle).toBe('running');
  });

  test('a release the host refuses is the error of the stop, unless it comes beside an error that already ends the start', async () => {
    const made = setup();
    await made.target.mountCard();
    made.load.mockResolvedValue({ kind: 'cancelled', started: false });
    made.host.release.mockRejectedValueOnce(new Error('held'));
    await expect(made.target.boot('Started at', signal(), made.run)).rejects.toThrow('held');
    const refused = setup();
    await refused.target.mountCard();
    refused.load.mockResolvedValue({ kind: 'refused', reason: 'no' });
    refused.host.release.mockRejectedValueOnce(new Error('held'));
    await expect(refused.target.boot('Started at', signal(), refused.run)).rejects.toEqual(new StartRefused('no'));
  });

  test('a start that runs the card without a part of its setup is a start: the card is held, and the failure is the run state, not a refusal', async () => {
    const made = setup();
    made.load.mockResolvedValue(
      ranCard({ setup: { kind: 'failed', what: 'the system package', reason: 'its parts are not built' } }),
    );
    await made.started();
    expect(made.target.mount()).toBe('/private/card.img');
    expect(made.host.release).not.toHaveBeenCalled();
    expect(made.firmware.stop).not.toHaveBeenCalled();
    expect(made.target.facts().lifecycle).toBe('running');
  });

  test('a refused load is an error the run logs once, and lets the card go', async () => {
    const made = setup();
    made.load.mockResolvedValue({ kind: 'refused', reason: 'no' });
    await made.target.mountCard();
    await expect(made.target.boot('Started at', signal(), made.run)).rejects.toEqual(new StartRefused('no'));
    expect(made.host.release).toHaveBeenCalledOnce();
    expect(made.target.starting()).toBe(false);
  });

  test('a release the host refuses keeps the card held, and a cancel stays the result beside it', async () => {
    const made = setup();
    await made.started();
    // the controller reports nothing running, yet the host still refuses the release
    made.firmware.emulatorLoaded.mockReturnValueOnce(true).mockReturnValue(false);
    made.host.release.mockRejectedValue(new Error('held'));
    made.load.mockResolvedValue({ kind: 'cancelled', started: false });
    expect(await made.target.reboot('reload', 'Reloaded at', signal(), made.run)).toEqual({ kind: 'cancelled' });
    expect(made.target.mount()).toBe('/private/card.img');
    expect(made.log).toHaveBeenCalledWith(expect.objectContaining({ level: 'warn', detail: 'held' }));
    made.firmware.emulatorLoaded.mockReturnValueOnce(true).mockReturnValue(false);
    made.load.mockResolvedValue({ kind: 'refused', reason: 'no' });
    await expect(made.target.reboot('reload', 'Reloaded at', signal(), made.run)).rejects.toThrow('no');
    expect(made.target.mount()).toBe('/private/card.img');
  });

  test('the unsaved workspace follows the build: a stale image pin starts again without it; a saved one is refused', async () => {
    const pinned = workspace();
    const stale = {
      ...pinned,
      document: {
        ...pinned.document,
        emulator: {
          ...emulatorOf(pinned.document),
          firmware: { ...emulatorOf(pinned.document).firmware, imageSha256: 'b'.repeat(64) },
        },
      },
    };
    const following = setup(stale, { slot: true });
    following.load.mockResolvedValueOnce({ kind: 'refused', reason: STALE });
    await following.started();
    expect(following.load.mock.calls.map(([s]) => s.imageSha256)).toEqual(['b'.repeat(64), undefined]);
    expect(following.load.mock.calls.map(([s]) => s.retriesUnpinned)).toEqual([true, false]);
    expect(emulatorOf(following.document.current()!).firmware.imageSha256).toBeNull();

    const saved = setup(stale);
    saved.load.mockResolvedValue({ kind: 'refused', reason: STALE });
    await saved.target.mountCard();
    await expect(saved.target.boot('Started at', signal(), saved.run)).rejects.toBeInstanceOf(StartRefused);
    expect(saved.load).toHaveBeenCalledOnce();
    expect(saved.load.mock.calls[0]![0].retriesUnpinned).toBe(false);
  });
});

describe('the running card loads again', () => {
  test('Reload and Cold Boot are the same load with the checkpoint kept or not, on the same card; a failure is an error', async () => {
    const made = setup();
    await made.started();
    expect(await made.target.reboot('reload', 'Reloaded at', signal(), made.run)).toBeUndefined();
    await made.target.reboot('cold', 'Cold boot at', signal(), made.run);
    expect(made.load.mock.calls.map(([s, why]) => [s.cold, why, s.card])).toEqual([
      [undefined, 'Started at', '/private/card.img'],
      [undefined, 'Reloaded at', '/private/card.img'],
      ['asked', 'Cold boot at', '/private/card.img'],
    ]);
    made.load.mockResolvedValueOnce({ kind: 'cancelled', started: true });
    expect(await made.target.reboot('reload', 'Reloaded at', signal(), made.run)).toEqual({ kind: 'cancelled' });
    expect(made.target.mount(), 'the card is still the running one').toBe('/private/card.img');
  });

  test('a refused load after which the controller runs the restored session leaves the card and the emulator as they were', async () => {
    const made = setup();
    await made.started();
    made.load.mockResolvedValueOnce({ kind: 'refused', reason: 'bad' });
    await expect(made.target.reboot('reload', 'Reloaded at', signal(), made.run)).rejects.toThrow('bad');
    expect(made.target.mount()).toBe('/private/card.img');
    expect(made.target.facts().lifecycle).toBe('running');
    expect(made.firmware.stop).not.toHaveBeenCalled();
    expect(made.host.release).not.toHaveBeenCalled();
  });

  test('a refusal after which the controller runs nothing needs no stop, and still lets the card go', async () => {
    const made = setup();
    await made.started();
    made.load.mockImplementationOnce(async () => {
      made.emulator.running = false;
      return { kind: 'refused', reason: 'bad' };
    });
    await expect(made.target.reboot('reload', 'Reloaded at', signal(), made.run)).rejects.toThrow('bad');
    expect(made.firmware.stop).not.toHaveBeenCalled();
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
    expect(made.target.mount()).toBeUndefined();
  });

  test('a cancelled load that left the previous session running leaves the card and the emulator as they were', async () => {
    const made = setup();
    await made.started();
    made.load.mockResolvedValueOnce({ kind: 'cancelled', started: false });
    expect(await made.target.reboot('reload', 'Reloaded at', signal(), made.run)).toEqual({ kind: 'cancelled' });
    expect(made.target.mount()).toBe('/private/card.img');
    expect(made.target.facts().lifecycle).toBe('running');
    expect(made.host.release).not.toHaveBeenCalled();
  });

  test('a cancelled load after which the controller runs nothing lets the card go', async () => {
    const made = setup();
    await made.started();
    made.load.mockImplementationOnce(async () => {
      made.emulator.running = false;
      return { kind: 'cancelled', started: false };
    });
    expect(await made.target.reboot('reload', 'Reloaded at', signal(), made.run)).toEqual({ kind: 'cancelled' });
    expect(made.target.mount()).toBeUndefined();
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
  });

  test('a changed runtime or DSP choice is another image: the pin of the old one is not offered, and the next load offers it again', async () => {
    const pinned = workspace();
    const made = setup({
      ...pinned,
      document: {
        ...pinned.document,
        emulator: {
          ...emulatorOf(pinned.document),
          firmware: { ...emulatorOf(pinned.document).firmware, imageSha256: 'b'.repeat(64) },
        },
      },
    });
    await made.started();
    made.document.edit((doc) => ({
      ...doc,
      emulator: { ...emulatorOf(doc), firmware: { ...emulatorOf(doc).firmware, runtime: false } },
    }));
    await made.target.reboot('reload', 'Runtime changed at', signal(), made.run);
    await made.target.reboot('reload', 'Reloaded at', signal(), made.run);
    expect(made.load.mock.calls.map(([s]) => [s.runtime, s.imageSha256])).toEqual([
      [true, 'b'.repeat(64)],
      [false, undefined],
      [false, 'b'.repeat(64)],
    ]);
  });

  test("an emulator the launcher loaded is adopted with no boot: its reload loads the app's file and choices, with no card, no checkpoint and no defaults", async () => {
    const made = setup();
    await expect(made.target.reboot('reload', 'Reloaded at', signal(), made.run)).rejects.toThrow(
      'No firmware is loaded.',
    );
    made.emulator.running = true; // the launcher loaded it
    await made.target.adopt(signal(), made.run);
    expect(made.load, 'adopting boots nothing').not.toHaveBeenCalled();
    expect(made.target.mount(), 'it is no workspace card').toBeUndefined();
    await made.target.reboot('reload', 'Reloaded at', signal(), made.run);
    expect(made.load).toHaveBeenCalledExactlyOnceWith(
      {
        path: '/launched.syx',
        card: undefined,
        runtime: false,
        dsp: false,
        workspace: expect.objectContaining({ needsSetUp: false }),
      },
      'Reloaded at',
      expect.anything(),
    );
    expect(made.host.resumePair).not.toHaveBeenCalled();
  });

  test('a rebuild follows the build only for the unsaved workspace, which takes the file as it is now', async () => {
    const pinned = setup();
    await pinned.target.rebuild();
    expect(pinned.firmware.reloadModules).toHaveBeenCalledWith(undefined);
    const following = setup(workspace(), { slot: true });
    await following.target.rebuild();
    await following.firmware.reloadModules.mock.calls[0]![0]!();
    expect(following.host.refollow).toHaveBeenCalledExactlyOnceWith('/workspaces/demo');
    expect(emulatorOf(following.document.current()!).firmware).toMatchObject({
      sha256: 'f'.repeat(64),
      imageSha256: null,
    });
    await pinned.target.refollow();
    expect(pinned.host.refollow, 'a pinned workspace is left as it is').not.toHaveBeenCalled();
  });
});

test('a write takes the card only while one is held, and its running state only when the mode asks for it', async () => {
  const made = setup();
  expect(made.target.capture('snapshot'), 'no card, nothing to read').toEqual({ capture: 'none' });
  await made.target.mountCard();
  expect(made.target.capture('overlay'), 'the card that starts is read for its first checkpoint').toEqual({
    capture: 'overlay',
    card: '/private/card.img',
  });
  expect(made.target.capture('none')).toEqual({ capture: 'none' });
  await made.target.boot('Started at', signal(), made.run);
  expect(made.target.capture('snapshot')).toEqual({ capture: 'snapshot', card: '/private/card.img' });
});

test('detach stops an emulator that runs although no card is held: the run state decides, not the card', async () => {
  const made = setup();
  made.emulator.running = true;
  expect(made.target.facts().lifecycle).toBe('running');
  await made.target.detach();
  expect(made.firmware.closeWorkspace).toHaveBeenCalledOnce();
  expect(made.target.facts().lifecycle).toBe('stopped');
});

test('a boot that an earlier page left, and that cannot be taken over, is stopped and its card let go', async () => {
  const made = setup();
  made.native.status.mockResolvedValue({ firmware: { card: '/private/card.img' } });
  made.host.cardOwner.mockResolvedValue({ workspace: 'w' });
  made.takeOver.mockRejectedValue(new Error('cannot take over'));
  await made.target.observe();
  await expect(made.target.adopt(signal(), made.run)).rejects.toThrow('cannot take over');
  expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
  expect(made.target.mount()).toBeUndefined();
});

test('detach closes the emulator, releases the card and clears what the card showed; preserve acts on the running card only; with no card nothing happens', async () => {
  const idle = setup();
  await idle.target.preserve();
  await idle.target.detach();
  expect(idle.host.preserve).not.toHaveBeenCalled();
  expect(idle.firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(idle.host.release).not.toHaveBeenCalled();

  const made = setup();
  await made.started();
  await made.target.preserve();
  expect(made.host.preserve).toHaveBeenCalledExactlyOnceWith('/private/card.img');
  await made.target.detach();
  expect(made.firmware.closeWorkspace).toHaveBeenCalledOnce();
  expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
  expect(made.clearCapture).toHaveBeenCalledOnce();
  expect(made.target.mount()).toBeUndefined();
  expect(made.target.facts()).toEqual({
    declared: true,
    selected: true,
    active: false,
    booting: false,
    lifecycle: 'stopped',
    native: { booting: false },
    staleModules: { update: [], noSource: [] },
  });
});

describe('the saved running state', () => {
  const resume = (token: string) => ({
    overlay: 'c'.repeat(64),
    token,
    main: 'm'.repeat(64),
    core: 'core',
    savedMs: 1,
  });
  const pairOf = (token: string) => ({
    token,
    main: 'm'.repeat(64),
    core: 'core',
    snap: `/${token}.snap`,
    dsp: `/${token}.dsp`,
  });

  test('is read from the document at each load: a Save writes a new pair, and the next Reload offers that one', async () => {
    const made = setup(
      workspace({ card: { origin: 'built', checkpoint: 'c'.repeat(64) }, resume: resume('a'.repeat(32)) }),
    );
    made.host.resumePair.mockImplementation(async (_root, doc) =>
      doc.emulator?.resume ? pairOf(doc.emulator.resume.token) : null,
    );
    await made.started();
    // the writer puts the machine fields of a Save onto the document: a new pair
    made.document.edit((doc) => ({ ...doc, emulator: { ...emulatorOf(doc), resume: resume('b'.repeat(32)) } }));
    await made.target.reboot('reload', 'Reloaded at', signal(), made.run);
    expect(made.load.mock.calls.map(([s]) => s.resumePair?.token)).toEqual(['a'.repeat(32), 'b'.repeat(32)]);
    expect(made.host.resumePair).toHaveBeenLastCalledWith(
      '/workspaces/demo',
      expect.objectContaining({ emulator: expect.objectContaining({ resume: resume('b'.repeat(32)) }) }),
      '/private/card.img',
    );
  });

  test('is not read when the document does not restore its checkpoint', async () => {
    const made = setup(workspace({ restoreCheckpoint: false }));
    await made.started();
    expect(made.host.resumePair).not.toHaveBeenCalled();
    expect(spec(made).resumePair).toBeUndefined();
  });
});

describe('what the planner reads of the target', () => {
  test('its lifecycle: starting while a load runs (a card mounted for it included), running once it has loaded, stopped after a detach', async () => {
    const made = setup();
    expect(made.target.facts().lifecycle).toBe('stopped');
    await made.target.mountCard();
    expect(made.target.facts().lifecycle).toBe('starting');
    let release!: (result: LoadResult) => void;
    made.load.mockImplementationOnce(() => new Promise<LoadResult>((resolve) => (release = resolve)));
    const booting = made.target.boot('Started at', signal(), made.run);
    await vi.waitFor(() => expect(made.load).toHaveBeenCalled());
    expect(made.target.facts().lifecycle).toBe('starting');
    release(ranCard());
    await booting;
    made.firmware.emulatorLoaded.mockReturnValue(true);
    expect(made.target.facts().lifecycle).toBe('running');
    await made.target.detach();
    made.firmware.emulatorLoaded.mockReturnValue(false);
    expect(made.target.facts().lifecycle).toBe('stopped');
  });

  test("its lifecycle is the emulator's own: loaded with no card reads running, a card whose boot failed reads stopped", async () => {
    const made = setup();
    made.firmware.emulatorLoaded.mockReturnValue(true);
    expect(made.target.facts()).toMatchObject({ active: false, lifecycle: 'running' });
    made.firmware.emulatorLoaded.mockReturnValue(false);
    await made.target.mountCard();
    await made.target.boot('Started at', signal(), made.run);
    // the card is mounted, and the emulator is not loaded (a reload failed, or it stopped): the card does not make it run
    expect(made.target.facts()).toMatchObject({ active: true, booting: false, lifecycle: 'stopped' });
  });

  test('booting only while a load runs', async () => {
    const made = setup();
    await made.target.mountCard();
    let release!: (result: LoadResult) => void;
    made.load.mockImplementationOnce(() => new Promise<LoadResult>((resolve) => (release = resolve)));
    const booting = made.target.boot('Started at', signal(), made.run);
    await vi.waitFor(() => expect(made.load).toHaveBeenCalled());
    expect(made.target.facts().booting).toBe(true);
    release(ranCard());
    await booting;
    expect(made.target.facts().booting).toBe(false);
    made.load.mockImplementationOnce(() => new Promise<LoadResult>((resolve) => (release = resolve)));
    const reloading = made.target.reboot('reload', 'Reloaded at', signal(), made.run);
    await vi.waitFor(() => expect(made.load).toHaveBeenCalledTimes(2));
    expect(made.target.facts().booting).toBe(true);
    release(ranCard());
    await reloading;
    expect(made.target.facts().booting).toBe(false);
  });

  test('a target that cannot be selected after the mount lets the card go', async () => {
    const made = setup();
    await made.target.mountCard();
    made.select.mockRejectedValueOnce(new Error('no port'));
    await expect(made.target.attach({ kind: 'emulator' })).rejects.toThrow('no port');
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
    expect(made.target.starting()).toBe(false);
    expect(made.target.facts().active).toBe(false);
  });

  test('a card-holding target with no document is an error, not a load of the launcher file', async () => {
    const made = setup();
    await made.started();
    made.document.close();
    await expect(made.target.reboot('reload', 'Reloaded at', signal(), made.run)).rejects.toThrow('No workspace');
    expect(made.load).toHaveBeenCalledOnce();
  });

  test('a detach that cannot close the emulator keeps the card held with it, and a repeat ends both; one that finds a card mounted for a start that never began lets it go', async () => {
    const made = setup();
    await made.started();
    made.firmware.closeWorkspace.mockRejectedValueOnce(new Error('stuck'));
    await expect(made.target.detach()).rejects.toThrow('stuck');
    expect(made.target.mount()).toBe('/private/card.img');
    expect(made.host.release).not.toHaveBeenCalled();
    await made.target.detach();
    expect(made.target.mount()).toBeUndefined();
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');

    const pending = setup();
    await pending.target.mountCard();
    await pending.target.detach();
    expect(pending.host.release).toHaveBeenCalledExactlyOnceWith('/private/card.img');
    expect(pending.target.starting()).toBe(false);
  });
});

describe('the boot counter before a stop of the workbench', () => {
  const reboot = (made: ReturnType<typeof setup>) => made.target.reboot('reload', 'Reloaded at', signal(), made.run);
  test.each([
    ['a healthy boot that is rebooted', true, 'reboot', {}, ['retry', 'load']],
    ['a healthy boot that is closed', true, 'detach', {}, ['retry', 'stop']],
    ['a boot with no FW_READY yet', false, 'detach', {}, ['stop']],
    ['a boot with a fault on record', true, 'detach', { fault: true }, ['stop']],
    ['a RETRY that fails still stops', true, 'detach', { retryFails: true }, ['retry', 'stop']],
  ] as const)('%s', async (_name, ready, how, patch, expected) => {
    const made = setup();
    made.load.mockImplementation(async () => (made.order.push('load'), ranCard()));
    await made.started();
    made.order.length = 0;
    Object.assign(made.boot, patch);
    if (ready) {
      made.boot.ready();
      await Promise.resolve();
    }
    await (how === 'reboot' ? reboot(made) : made.target.detach());
    expect(made.order).toEqual(expected);
  });
});

describe('a boot another page started', () => {
  const booting = { job: { kind: 'boot', wall_seconds: 3, card: '/mount/card.img' } } satisfies ControllerStatus;
  const ran = { firmware: { card: '/mount/card.img' } } satisfies ControllerStatus;
  const owner = { workspace: 'fixture', base: 'b'.repeat(64) };

  test('the wait ends with the boot, and its card is taken over as the workspace card', async () => {
    const made = setup();
    made.host.cardOwner.mockResolvedValue(owner);
    made.native.status.mockResolvedValueOnce(booting).mockResolvedValue(ran);
    await made.target.settle(signal());
    expect(made.native.next).toHaveBeenCalledTimes(1);
    expect(made.target.facts().native).toEqual({ booting: false, card: { path: '/mount/card.img', ...owner } });
    await made.target.adopt(signal(), made.run);
    expect(made.native.join).toHaveBeenCalled();
    expect(made.target.mount()).toBe('/mount/card.img');
    // a later Reload loads that card from the document, as for a card this page mounted
    await made.target.reboot('reload', 'Reloaded at', signal(), made.run);
    expect(spec(made).card).toBe('/mount/card.img');
  });

  test.each([
    ['a cold boot is set up and checkpointed', false, 1],
    ['a resume of the checkpoint is set up and not checkpointed', true, 0],
  ])('a card it left is given what a boot gives: %s', async (_name, resumed, raised) => {
    const made = setup();
    made.host.cardOwner.mockResolvedValue(owner);
    made.native.status.mockResolvedValue(ran);
    made.takeOver.mockResolvedValue(ranCard({ resumed }));
    await made.target.observe();
    await made.target.adopt(signal(), made.run);
    const [taken] = made.takeOver.mock.calls[0]!;
    expect(taken).toMatchObject({ path: '/fw.syx', card: '/mount/card.img' });
    expect(taken.workspace.needsSetUp, 'the same rule as a boot: a built card not yet set up').toBe(true);
    expect(made.booted).toHaveBeenCalledTimes(raised);
    expect(made.load).not.toHaveBeenCalled();
  });

  test('a stop of the run during the takeover lets the emulator and the card go together', async () => {
    const made = setup();
    made.host.cardOwner.mockResolvedValue(owner);
    made.native.status.mockResolvedValue(ran);
    made.takeOver.mockResolvedValue({ kind: 'cancelled', started: true });
    await made.target.observe();
    expect(await made.target.adopt(signal(), made.run)).toEqual({ kind: 'cancelled' });
    expect(made.firmware.stop).toHaveBeenCalledOnce();
    expect(made.host.release).toHaveBeenCalledExactlyOnceWith('/mount/card.img');
    expect(made.target.mount()).toBeUndefined();
    expect(made.target.facts().lifecycle).toBe('stopped');
  });

  test('a stop of the run cancels that boot', async () => {
    const made = setup();
    const stop = new AbortController();
    made.native.status.mockResolvedValue(booting);
    made.native.next.mockImplementation(async () => stop.abort());
    await made.target.settle(stop.signal);
    expect(made.native.cancel).toHaveBeenCalledOnce();
  });

  test('a boot that failed leaves nothing to take over', async () => {
    const made = setup();
    made.native.status.mockResolvedValueOnce(booting).mockResolvedValue({ firmware: null });
    await made.target.settle(signal());
    expect(made.target.facts().native).toEqual({ booting: false });
    expect(made.native.cancel).not.toHaveBeenCalled();
  });
});
