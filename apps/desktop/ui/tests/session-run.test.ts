// The queue and the executor on the whole session: a write that is running, a slow write, a boot that is interrupted, a build that fails, and
// the order of a command's steps in the job.
import { type SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { expect, onTestFinished, test, vi } from 'vitest';
import { mounted, recoveryWrites, setup, slot, started, ranCard } from './fixtures/session-harness';

test('a new unsaved workspace that cannot be built leaves the old one running and the app attached to it', async () => {
  const { workspace, host, firmware, log } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValueOnce(created);
  host.mount.mockResolvedValue(mounted(created));
  await workspace.newFromFirmware({ path: '/one.syx' });
  host.track.mockClear();
  host.createUnsaved.mockRejectedValueOnce(new Error('not a supported firmware image'));
  host.digest.mockResolvedValue('d1');
  expect(await workspace.newFromFirmware({ path: '/bad.syx' })).toBe(false);
  expect(log.filter((line) => line.level === 'error')).toEqual([
    expect.objectContaining({ text: expect.stringMatching(/: failed: not a supported firmware image$/) }),
  ]);
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(host.track).not.toHaveBeenCalled();
  expect(workspace.card()).toBe('/private/card.img');
  expect(workspace.saved()).toEqual(created);
});

test('a new unsaved workspace sends the plan of its card to the host, and a card the user gave gets none', async () => {
  const { workspace, host, prepareCard } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  const plan = {
    files: [{ path: 'digikit/system.dksp', from: { kind: 'package' as const } }],
    selection: [],
    setUp: false,
  };
  prepareCard.mockResolvedValue(plan);
  await workspace.newFromFirmware({ path: '/fw/First.syx' });
  expect(prepareCard).toHaveBeenCalledExactlyOnceWith('/fw/First.syx', true, expect.any(Function));
  expect(host.createUnsaved).toHaveBeenLastCalledWith(
    expect.objectContaining({ firmware: '/fw/First.syx', prepared: plan }),
  );
  // no plan (nothing to install, or it could not be made): the request carries none and the after-boot install stays
  prepareCard.mockResolvedValue(undefined);
  await workspace.newFromFirmware({ path: '/fw/Second.syx' });
  expect(host.createUnsaved.mock.lastCall![0]).not.toHaveProperty('prepared');
  // the user's card is their own: it is never asked for a plan
  prepareCard.mockClear();
  await workspace.newFromFirmware({ path: '/fw/Third.syx', card: '/my/card' });
  expect(prepareCard).not.toHaveBeenCalled();
});

test('Choose file shows its steps in order, in a job of the workspace and then one of the emulator, and a slow step already shows', async () => {
  const { workspace, host, firmware, jobs, log } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValueOnce(created);
  host.mount.mockResolvedValue(mounted(created));
  await workspace.newFromFirmware({ path: '/fw/First.syx' }); // the unsaved workspace now runs a card: its change is read first
  // its cold boot's checkpoint runs when the run has ended
  await vi.waitFor(() => expect(jobs.busy('library')).toBe(false));
  const before = log.length;
  let finish!: (value: SavedWorkspace) => void;
  host.createUnsaved.mockReturnValue(new Promise((resolve) => (finish = resolve)));
  host.mount.mockResolvedValue(mounted(created));
  const done = workspace.newFromFirmware({ path: '/fw/Chosen_OS1.syx' });
  await vi.waitFor(() => expect(jobs.currentJob()?.detail).toBe('Building card…'));
  expect(jobs.currentJob()?.label).toBe('Opening Chosen_OS1.syx');
  finish(created);
  await done;
  await vi.waitFor(() => expect(jobs.busy('library')).toBe(false));
  const mine = log.slice(before);
  // the read of the running card is the job's first step: the command is one job from the first moment
  const steps = mine.map((line) => line.text.replace(/ \d+\.\d s$/, ' 0.0 s'));
  expect(steps).toEqual([
    'Opening Chosen_OS1.syx…', // the read of the running card, a job of the workspace that ends with its answer
    'Checking the current workspace…',
    'Opening Chosen_OS1.syx: done in 0.0 s',
    'Opening Chosen_OS1.syx…', // the plan: a job of the workspace to the boot
    'Building card…',
    'Closing the previous workspace…',
    'Mounting card…',
    'Opening Chosen_OS1.syx: done in 0.0 s',
    'Loading Chosen_OS1.syx…', // the boot: a job of the emulator
    'Card mounted.',
    'Loading Chosen_OS1.syx: done in 0.0 s',
    'Saving checkpoint…', // the cold boot finished: its own checkpoint, a job of the workspace
    'Saving checkpoint: done in 0.0 s',
  ]);
  expect(firmware.load).toHaveBeenCalledTimes(2);
  expect(jobs.currentJob()).toBeUndefined();
});

test('a firmware picked during a boot stops that boot and boots the new file once', async () => {
  const { workspace, host, firmware, jobs } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  const cancelled = vi.fn();
  // the first load ends cancelled when the run's signal aborts, like the controller's cancel
  firmware.load.mockImplementationOnce(async (_spec, _why, run) => {
    await new Promise<void>((resolve) =>
      run.signal.addEventListener('abort', () => (cancelled(), resolve()), { once: true }),
    );
    return { kind: 'cancelled', started: false };
  });
  const first = workspace.newFromFirmware({ path: '/one.syx' });
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(true));
  expect(await workspace.newFromFirmware({ path: '/two.syx' })).toBe(true);
  await first;
  expect(cancelled).toHaveBeenCalledOnce();
  expect(firmware.load).toHaveBeenCalledTimes(2);
  expect(host.createUnsaved.mock.calls.map((c) => c[0].firmware)).toEqual(['/one.syx', '/two.syx']);
  // the cold boot's own checkpoint is an event that runs when the run has ended
  await vi.waitFor(() => expect(jobs.busy('library')).toBe(false));
  expect(jobs.busy('emulator')).toBe(false);
});

test('a target pick during a boot runs at once, and the boot goes on in the background and finishes', async () => {
  const { workspace, host, firmware, jobs } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  let finish!: () => void;
  firmware.load.mockImplementationOnce(
    () => new Promise((resolve) => (finish = () => resolve(ranCard({ resumed: true })))),
  );
  const first = workspace.newFromFirmware({ path: '/one.syx' });
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(true));
  expect(await workspace.pickTarget({ kind: 'midi', port: 'USB' })).toBe(true);
  expect(jobs.busy('emulator'), 'the switch left the boot alone').toBe(true);
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(await workspace.pickTarget({ kind: 'midi', port: 'USB' }), 'the target already selected is a no-op').toBe(
    true,
  );
  finish();
  expect(await first).toBe(true);
  expect(workspace.card()).toBe('/private/card.img');
});

test('Stop Emulator during a boot cancels it, stops what it started and releases the card', async () => {
  const { workspace, host, firmware, jobs, session } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  firmware.load.mockImplementationOnce(async (_spec, _why, run) => {
    await new Promise<void>((resolve) => run.signal.addEventListener('abort', () => resolve(), { once: true }));
    return { kind: 'cancelled', started: true };
  });
  const first = workspace.newFromFirmware({ path: '/one.syx' });
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(true));
  expect(session.emulatorLifecycle()).toBe('starting');
  expect(await session.submit({ kind: 'stopEmulator' })).toEqual({ kind: 'done' });
  await first;
  expect(host.release).toHaveBeenCalledWith('/private/card.img');
  expect(workspace.card()).toBeUndefined();
  expect(session.emulatorLifecycle()).toBe('stopped');
  expect(jobs.busy('emulator')).toBe(false);
});

test("Don't Save deletes the working folder only after the autosave write that runs has ended, and nothing writes it back", async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, decide, saved } = setup();
  await workspace.open();
  workspace.setName('Changed');
  const order: string[] = [];
  let finish!: () => void;
  host.persist.mockImplementationOnce(
    ({ root }) =>
      new Promise((resolve) => {
        order.push('write starts');
        finish = () => {
          order.push('write ends');
          resolve({ root });
        };
      }),
  );
  host.discardRecovery.mockImplementation(async () => void order.push('discard'));
  await vi.advanceTimersByTimeAsync(4000);
  expect(order).toEqual(['write starts']);
  decide.mockResolvedValueOnce('discard');
  const quitting = workspace.quit();
  await vi.advanceTimersByTimeAsync(1000);
  expect(order, 'the folder is not deleted under a write that runs').toEqual(['write starts']);
  finish();
  expect(await quitting).toBe('quit');
  expect(order).toEqual(['write starts', 'write ends', 'discard']);
  workspace.setName('Late edit');
  await vi.advanceTimersByTimeAsync(130_000);
  expect(recoveryWrites(host), 'the autosave is off once the changes are being dropped').toHaveLength(1);
  expect(host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
});

test('a write that takes more than 30 s asks before quit goes on: Keep Waiting waits again, Quit Anyway goes on, Cancel stays', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, decide, slow } = setup();
  await workspace.open();
  workspace.setName('Changed');
  host.persist.mockImplementationOnce(() => new Promise(() => {}));
  await vi.advanceTimersByTimeAsync(4000);
  decide.mockResolvedValue('discard');
  slow.mockResolvedValueOnce('wait').mockResolvedValueOnce('cancel');
  const quitting = workspace.quit();
  await vi.advanceTimersByTimeAsync(29_999);
  expect(slow).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(slow).toHaveBeenCalledExactlyOnceWith({
    message: 'Saving is taking too long.',
    leave: 'Quit Anyway',
    wait: 'Keep Waiting',
  });
  await vi.advanceTimersByTimeAsync(30_000);
  expect(slow, 'Keep Waiting asks again after the next 30 s').toHaveBeenCalledTimes(2);
  expect(await quitting, 'Cancel stays').toBe('stay');
  expect(host.discardRecovery).not.toHaveBeenCalled();
  slow.mockResolvedValueOnce('leave');
  const again = workspace.quit();
  await vi.advanceTimersByTimeAsync(30_000);
  expect(await again, 'Quit Anyway').toBe('quit');
});

test('a Close with a write that takes too long names Close Anyway', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, slow } = setup();
  await workspace.open();
  workspace.setName('Changed');
  host.persist.mockImplementationOnce(() => new Promise(() => {}));
  await vi.advanceTimersByTimeAsync(4000);
  slow.mockResolvedValueOnce('cancel');
  const closing = workspace.close();
  await vi.advanceTimersByTimeAsync(30_000);
  await closing;
  expect(slow).toHaveBeenCalledWith(expect.objectContaining({ leave: 'Close Anyway' }));
  expect(workspace.saved(), 'Cancel keeps the workspace open').toBeDefined();
});

test("Save while the boot runs is a job of the workspace beside the boot job: it writes at once, and the cold boot's own checkpoint follows it", async () => {
  const { workspace, session, host, firmware, jobs } = setup();
  await workspace.open();
  let end!: () => void;
  // the boot holds the emulator job
  firmware.load.mockImplementationOnce(async () => {
    await new Promise<void>((resolve) => (end = resolve));
    return ranCard();
  });
  const starting = workspace.start();
  await vi.waitFor(() => expect(jobs.currentJob()?.label).toBe('Loading firmware.syx'));
  expect(session.explain({ kind: 'save' })).toMatchObject({ enabled: true });
  expect(session.explain({ kind: 'close' })).toMatchObject({ enabled: true });
  expect(session.explain({ kind: 'reload', cold: false })).toMatchObject({ enabled: false });
  host.persist.mockClear();
  expect(await session.submit({ kind: 'save' })).toEqual({ kind: 'done' });
  expect(jobs.busy('emulator'), 'the boot job goes on').toBe(true);
  end();
  expect(await starting).toBe(true);
  // the cold boot finished: the card is as saved, so the running state goes to the folder of a saved workspace
  await vi.waitFor(() =>
    expect(host.persist.mock.calls.map(([input]) => [input.target, input.capture])).toEqual([
      ['folder', 'none'],
      ['folder', 'snapshot'],
    ]),
  );
});
