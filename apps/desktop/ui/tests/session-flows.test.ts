// The session's wiring across commands, on a fake host: the emulator commands reach firmware, a leave that fails keeps the workspace and its
// recovery copy, Quit cancels a question, and the target, hardware and autosave flows write what they should. What a command decides is the
// planner's (session-planner*.test.ts); here each effect is shown to run.
import { EMULATOR_JOB } from '../src/session/resources';
import type { Hold } from '../src/session/session-state';
import type { LeaveChoice } from '../src/workspace/workspace-decisions';
import { expect, onTestFinished, test, vi } from 'vitest';
import {
  CARD,
  asked,
  bench,
  createHardware,
  dialogOpen,
  folderWrites,
  launch,
  recoveryWrites,
  setup,
  started,
} from './fixtures/session-harness';

test("Close with Don't Save whose open of the unsaved slot fails keeps the workspace and its recovery copy", async () => {
  const { workspace, host, saved, log } = setup();
  await workspace.open();
  workspace.setName('Changed');
  host.openSlot.mockRejectedValueOnce(new Error('slot unreadable'));
  expect(await workspace.close()).toBe(false);
  expect(host.discardRecovery, 'the copy of the workspace that stays open is not deleted').not.toHaveBeenCalled();
  expect(workspace.saved()?.root).toBe(saved.root);
  expect(log.filter((line) => line.level === 'error')).toEqual([
    expect.objectContaining({ text: expect.stringMatching(/: failed: slot unreadable$/) }),
  ]);
});

test("Close with Don't Save leaves no write of the folder and deletes the recovery copy once; a failed Save stays open and deletes nothing", async () => {
  const dropping = setup();
  await dropping.workspace.open();
  dropping.workspace.setName('Changed');
  expect(await dropping.workspace.close()).toBe(true);
  expect(folderWrites(dropping.host)).toHaveLength(0);
  expect(dropping.host.discardRecovery).toHaveBeenCalledExactlyOnceWith(dropping.saved.document.id);

  const saving = setup({ choice: 'save' });
  await saving.workspace.open();
  saving.workspace.setName('Changed');
  saving.host.persist.mockRejectedValueOnce(new Error('disk full'));
  expect(await saving.workspace.close()).toBe(false);
  expect(saving.workspace.saved()?.root).toBe(saving.saved.root);
  expect(saving.host.openSlot).not.toHaveBeenCalled();
  expect(saving.host.discardRecovery).not.toHaveBeenCalled();
});

test("Quit with Don't Save leaves no write of the folder; a failed Save stays open", async () => {
  const dropping = setup();
  await dropping.workspace.open();
  dropping.workspace.setName('Changed');
  expect(await dropping.workspace.quit()).toBe('quit');
  expect(folderWrites(dropping.host)).toHaveLength(0);

  const saving = setup({ choice: 'save' });
  await saving.workspace.open();
  saving.workspace.setName('Changed');
  saving.host.persist.mockRejectedValueOnce(new Error('disk full'));
  expect(await saving.workspace.quit()).toBe('stay');
  expect(saving.host.discardRecovery).not.toHaveBeenCalled();
});

test('a Quit writes the card once; one that cannot read it leaves it to the host, which has the document again', async () => {
  let held: Hold[] = [];
  const made = () => setup({ choice: 'save', holds: () => held });

  const reading = made();
  await reading.workspace.open();
  await reading.workspace.start();
  reading.host.persist.mockClear();
  expect(await reading.workspace.quit()).toBe('quit');
  expect(folderWrites(reading.host)).toHaveLength(1);

  const unread = made();
  await unread.workspace.open();
  await unread.workspace.start();
  held = [{ label: 'Loading', cancellable: true, claims: EMULATOR_JOB }];
  expect(await unread.workspace.quit()).toBe('keep');
  // the quit's own cleanup makes the host drop what it tracks: the document is sent again after it
  const { track, discardRecovery } = unread.host;
  expect(track.mock.invocationCallOrder.at(-1)).toBeGreaterThan(discardRecovery.mock.invocationCallOrder.at(-1)!);
  expect(track.mock.calls.at(-1)).toEqual([unread.workspace.saved()?.document, unread.saved.root]);
});

test('a Quit while the start builds its card does not wait for it', async () => {
  const { workspace, host } = setup();
  host.createUnsaved.mockReturnValue(new Promise(() => {}));
  void workspace.startup({ ...launch, syx: '/firmware.syx' }, false);
  await vi.waitFor(() => expect(host.createUnsaved).toHaveBeenCalled());
  expect(await workspace.quit()).toBe('quit');
});

test('Quit cancels the New Workspace dialog that is open and goes on at once, without asking about a write', async () => {
  const { workspace, slow } = setup();
  await workspace.open();
  const creating = workspace.newWorkspace();
  await dialogOpen(workspace);
  expect(await workspace.quit()).toBe('quit');
  expect(await creating, 'the dialog closed as a Cancel').toBe(false);
  expect(workspace.draft()).toBe(false);
  expect(slow).not.toHaveBeenCalled();
});

test('Quit during a native pick waits for the pick, and the picked workspace opens first', async () => {
  const { workspace, host } = setup();
  await workspace.open();
  let choose!: (path: string) => void;
  host.pick.mockReturnValueOnce(new Promise<string>((resolve) => (choose = resolve)));
  host.open.mockClear();
  const opening = workspace.open();
  await vi.waitFor(() => expect(host.pick).toHaveBeenCalled());
  const quitting = workspace.quit();
  choose('/chosen');
  expect(await opening, 'the pick was not discarded').toBe(true);
  expect(host.open).toHaveBeenCalledWith('/chosen');
  expect(await quitting).toBe('quit');
});

test("Quit cancels the Save and Don't Save question of a Close and asks its own", async () => {
  const { workspace, decide, slow } = setup();
  await workspace.open();
  workspace.setName('Changed');
  decide.mockImplementationOnce(
    (_prompt, signal) =>
      new Promise<LeaveChoice>((resolve) => signal?.addEventListener('abort', () => resolve('cancel'), { once: true })),
  );
  const closing = workspace.close();
  await vi.waitFor(() => expect(decide).toHaveBeenCalledOnce());
  expect(await workspace.quit()).toBe('quit');
  expect(await closing, 'the Close was answered Cancel').toBe(false);
  expect(decide).toHaveBeenCalledTimes(2);
  expect(slow).not.toHaveBeenCalled();
});

test('a switch of target, then Save, writes once with the latest document', async () => {
  const { workspace, host, saved } = setup();
  await workspace.open();
  await workspace.pickTarget({ kind: 'midi', port: 'One' });
  await workspace.pickTarget({ kind: 'midi', port: 'Two' });
  expect(folderWrites(host)).toHaveLength(0);
  await workspace.save();
  expect(folderWrites(host)).toEqual([
    asked('folder', saved.root, expect.objectContaining({ target: 'hardware', hardware: { port: 'Two' } }), 'none'),
  ]);
  expect(workspace.edited()).toBe(false);
});

test('a switch to hardware and back leaves the emulator and its card running, and each target is recorded', async () => {
  const { workspace, host, firmware } = setup();
  await workspace.open();
  await workspace.start();
  // the cold boot's checkpoint is the one write to the folder
  host.persist.mockClear();
  await workspace.pickTarget({ kind: 'midi', port: 'USB' });
  expect(workspace.saved()?.document.target).toBe('hardware');
  expect(folderWrites(host)).toHaveLength(0);
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(workspace.card()).toBe(CARD);
  expect(workspace.hasEmulator()).toBe(true);
  await workspace.pickTarget({ kind: 'emulator' });
  expect(workspace.saved()?.document.target).toBe('emulator');
  expect(workspace.saved()?.document.hardware?.port).toBe('USB');
  expect(workspace.card()).toBe(CARD);
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
});

test('Save on hardware writes the document, and the mounted card with its running state; a hardware workspace saves no card', async () => {
  const { workspace, host, saved, log } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.pickTarget({ kind: 'midi', port: 'USB' });
  await workspace.save();
  expect(folderWrites(host).at(-1)).toEqual(
    asked('folder', saved.root, expect.objectContaining({ target: 'hardware' }), 'snapshot', CARD),
  );
  expect(log.filter((line) => line.level === 'error')).toEqual([]);

  const only = setup();
  only.host.open.mockResolvedValue(bench());
  await only.workspace.open();
  expect(only.workspace.card()).toBeUndefined();
  await only.workspace.save();
  expect(folderWrites(only.host)).toEqual([asked('folder', '/workspaces/bench', bench().document, 'none')]);
  expect(only.log.filter((line) => line.level === 'error')).toEqual([]);
  // nothing here asks for an emulator: start and revert do nothing, and no error comes up
  await only.workspace.start();
  await only.workspace.revert();
  expect(only.host.mount).not.toHaveBeenCalled();
  expect(only.workspace.error()).toBeUndefined();
});

test('a new hardware workspace takes the model of the identified device, in a folder or in the unsaved slot', async () => {
  const { workspace, host, hardware, selectTarget } = await started(setup());
  const made = bench('/chosen');
  host.createHardware.mockResolvedValue(made);
  await createHardware(workspace, 'USB', 'folder', 'Untitled Workspace');
  // the device target opens the port it is given, then reads the device on it
  expect(selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'USB' });
  expect(hardware.read).toHaveBeenCalledOnce();
  expect(host.createHardware).toHaveBeenCalledWith('/chosen', 'Untitled Workspace', 'fixture', 'USB');
  expect(workspace.saved()).toBe(made);
  expect(workspace.card()).toBeUndefined();

  const slotted = bench('/state/unsaved');
  host.createUnsavedHardware.mockResolvedValue(slotted);
  await createHardware(workspace, 'USB', 'slot', 'Untitled Workspace');
  expect(host.createUnsavedHardware).toHaveBeenCalledWith('fixture', 'USB');
  expect(workspace.saved()?.root).toBe(slotted.root);
  expect(workspace.name()).toBe('Untitled Workspace');

  // a device that does not answer makes no workspace
  host.createHardware.mockClear();
  hardware.read.mockRejectedValueOnce(new Error('no answer'));
  await createHardware(workspace, 'USB', 'folder', 'Untitled Workspace');
  expect(host.createHardware).not.toHaveBeenCalled();
});

test('a saved workspace is not autosaved: its changed card is copied to the recovery copy, once, and the folder has only the checkpoint of the boot', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, saved } = setup();
  await workspace.open();
  await workspace.start();
  host.digest.mockResolvedValue('d2');
  await vi.advanceTimersByTimeAsync(120_000);
  // the cold boot wrote its checkpoint to the folder (the card was as saved), then the changed card was copied to the recovery copy
  expect(folderWrites(host)).toEqual([asked('folder', saved.root, saved.document, 'snapshot', CARD)]);
  expect(recoveryWrites(host)).toEqual([asked('working', saved.root, saved.document, 'overlay', CARD)]);
  await vi.advanceTimersByTimeAsync(480_000);
  expect(recoveryWrites(host), 'the card is as it was at the copy').toHaveLength(1);
  expect(folderWrites(host)).toHaveLength(1);
});

test('Set Up Emulator is disabled with the reason while a job runs, and its handler does nothing', async () => {
  const { workspace, session, host, jobs } = setup();
  host.open.mockResolvedValue(bench());
  await workspace.open();
  expect(session.explain({ kind: 'setUpEmulator' })).toEqual({ visible: true, enabled: true });
  host.pick.mockClear();
  let release = () => {};
  const running = jobs.runJob('Uploading', { group: 'library' }, () => new Promise<void>((r) => (release = r)));
  expect(session.explain({ kind: 'setUpEmulator' })).toEqual({
    visible: true,
    enabled: false,
    reason: 'Wait for Uploading to finish',
    holder: 'Uploading',
  });
  expect(await workspace.setUpEmulator()).toBe(false);
  expect(host.addEmulator).not.toHaveBeenCalled();
  expect(host.pick).not.toHaveBeenCalled();
  release();
  await running;
});
