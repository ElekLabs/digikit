// The session's wiring on a fake host: a command through `submit` reaches the owners' verbs (the host, the document, the card, the writer,
// the layout) and the read side shows the result. What a command decides is the planner's (session-planner*.test.ts).
import { emulatorOf } from '@digi/workbench-core/host/workspace.ts';
import { expect, onTestFinished, test, vi } from 'vitest';
import type { LoadResult } from '../src/emulator/firmware';
import {
  CARD,
  asked,
  bench,
  createEmulator,
  dialogOpen,
  document,
  folderWrites,
  found,
  mounted,
  recoveryWrites,
  setup,
  slot,
  started,
  when,
  ranCard,
} from './fixtures/session-harness';

test('a saved workspace opens while offline, then Start mounts the card', async () => {
  const { workspace, saved, host, firmware } = setup({ loaded: false });
  await workspace.open();
  expect(firmware.load).not.toHaveBeenCalled();
  await workspace.start();
  await workspace.save();
  expect(folderWrites(host).at(-1)).toEqual(asked('folder', saved.root, saved.document, 'snapshot', CARD));
});

test('a failed save keeps the active workspace, then Save As redirects future saves to the fork', async () => {
  const { workspace, host, saved, log } = setup();
  await workspace.open();
  await workspace.start();
  host.persist.mockRejectedValueOnce(new Error('disk full'));
  await workspace.save();
  expect(workspace.saved()).toEqual(saved);
  expect(log.filter((line) => line.level === 'error')).toEqual([
    expect.objectContaining({ text: expect.stringMatching(/: failed: disk full$/) }),
  ]);
  workspace.setName('Renamed');
  host.persist.mockRejectedValueOnce(new Error('disk full'));
  await workspace.save();
  expect(workspace.edited(), 'a failed save leaves the document changed').toBe(true);
  expect(workspace.error()?.text).toBe('Workspace not saved. disk full.');
  await workspace.saveAs();
  expect(host.saveAs).toHaveBeenCalledWith(expect.objectContaining({ from: saved.root, card: CARD }));
  await workspace.save();
  expect(folderWrites(host).at(-1)).toEqual(
    asked('folder', '/chosen', expect.objectContaining({ name: 'chosen' }), 'snapshot', CARD),
  );
});

test('a DSP selection is an edit: the report is copied at once, the selection reaches the folder with Save, and the working card is left alone', async () => {
  const { workspace, host, saved, firmware } = setup();
  await workspace.open();
  await workspace.start();
  // the cold boot's checkpoint is the one write to the folder
  host.persist.mockClear();
  workspace.setName('Draft name');
  const dsp = { module: 'some/fx', reportFolder: `dsp/${'a'.repeat(64)}` };
  const update = { ...saved, document: { ...saved.document, dsp } };
  const source = { folder: '/picked/report', sha256: 'b'.repeat(64) };
  await workspace.saveDsp(dsp.module, source);
  expect(host.copyDspReport).toHaveBeenCalledWith(saved.root, dsp.module, source);
  expect(folderWrites(host)).toHaveLength(0);
  expect(workspace.edited()).toBe(true);
  // choosing the module again keeps the report it has
  await workspace.saveDsp(dsp.module);
  expect(workspace.saved()?.document.dsp).toEqual(dsp);
  await expect(workspace.saveDsp('Not A Module')).rejects.toThrow('module ID');
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(workspace.saved()?.document.dsp).toEqual(dsp);
  expect(workspace.name()).toBe('Draft name');
  expect(workspace.card()).toBe('/private/card.img');
  await workspace.save();
  expect(folderWrites(host).at(-1)).toEqual(
    asked('folder', saved.root, expect.objectContaining({ dsp, name: 'Draft name' }), 'snapshot', CARD),
  );

  host.open.mockResolvedValueOnce({ ...update, root: '/moved/demo' });
  await workspace.open('/moved/demo');
  expect(workspace.dspWorkspace()?.document.dsp).toEqual(dsp);
  expect(workspace.dspWorkspace()?.root).toBe('/moved/demo');
});

test('a firmware makes a new unsaved workspace: a card never set up is loaded as such and the host tracks its document for quit', async () => {
  const { workspace, host, firmware } = setup({ loaded: false });
  await workspace.startup({ loaded: false, syx: '/fw.syx', card: '/card.img', runtime: false }, false);
  expect(host.createUnsaved).toHaveBeenCalledWith({
    firmware: '/fw.syx',
    card: '/card.img',
    runtime: false,
    dsp: true,
  });
  expect(firmware.load.mock.calls[0]![0]).toMatchObject({ card: '/private/card.img', workspace: { needsSetUp: true } });
  expect(host.track).toHaveBeenLastCalledWith(
    expect.objectContaining({ name: 'Untitled Workspace' }),
    '/state/unsaved',
  );
});

test('leaving the unsaved slot for another workspace checkpoints its card, and the slot is not a recent', async () => {
  const { workspace, host, workspaces } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(workspaces.recent()).toEqual([]);
  await workspace.open('/workspaces/demo');
  expect(folderWrites(host)).toContainEqual(asked('folder', '/state/unsaved', created.document, 'snapshot', CARD));
  expect(workspaces.recent().map((r) => r.root)).toEqual(['/workspaces/demo']);
});

test('Save of the unsaved slot names the workspace by the folder the user chose', async () => {
  const { workspace, host } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  host.pick.mockResolvedValue('/Music/foo');
  await workspace.newFromFirmware({ path: '/fw.syx' });
  await workspace.save();
  expect(host.saveAs.mock.calls[0]![0].document.name).toBe('foo');
});

test('an edit made while Save runs stays, the workspace stays changed, and the autosave writes it to the working folder', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, saved } = setup();
  await workspace.open();
  workspace.setName('One');
  let finish!: () => void;
  host.persist.mockImplementationOnce(({ root }) => new Promise((resolve) => (finish = () => resolve({ root }))));
  const saving = workspace.save();
  await vi.advanceTimersByTimeAsync(0);
  workspace.setName('Two');
  finish();
  await saving;
  expect(folderWrites(host)).toHaveLength(1);
  expect(workspace.name()).toBe('Two');
  expect(workspace.edited()).toBe(true);
  expect(host.discardRecovery, 'the copy stays: it holds the edit').not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(4000);
  expect(recoveryWrites(host)).toEqual([
    asked('working', saved.root, expect.objectContaining({ name: 'Two' }), 'none'),
  ]);
});

test('Save As gives the copy a new id, keeps the edits not saved yet, and the copy is the open workspace', async () => {
  const { workspace, host, saved } = setup();
  await workspace.open();
  workspace.setName('Edited');
  await workspace.saveAs();
  const given = host.saveAs.mock.calls[0]![0];
  expect(given.from).toBe(saved.root);
  expect(given.document.id).not.toBe(saved.document.id);
  expect(given.document.name, 'the folder the user chose names the copy').toBe('chosen');
  expect(workspace.saved()).toEqual({ root: '/chosen', document: given.document });
  expect(host.discardRecovery).toHaveBeenCalledWith(saved.document.id);
});

test('leaving the slot by a new workspace saves the running state; the autosave never does', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host } = await started(setup());
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  // the host's answer names the checkpoint of the card it read
  host.persist.mockImplementation(async ({ root }) => ({
    root,
    machine: { checkpoint: 'd'.repeat(64), imageSha256: null },
  }));
  await workspace.newFromFirmware({ path: '/fw.syx' });
  // the cold boot that just finished wrote its checkpoint to the slot folder by itself
  await vi.advanceTimersByTimeAsync(0);
  expect(folderWrites(host).at(-1)).toMatchObject({ capture: 'snapshot' });
  host.persist.mockClear();
  host.digest.mockResolvedValue('d2');
  await vi.advanceTimersByTimeAsync(120_000);
  expect(folderWrites(host), 'the autosave is the overlay alone').toEqual([
    asked('folder', '/state/unsaved', expect.objectContaining({ id: created.document.id }), 'overlay', CARD),
  ]);
  host.persist.mockClear();
  // the dialog's Create answers the New Workspace command; the slot is saved when the new workspace replaces it
  const made = document('/chosen', 'Untitled Workspace');
  host.create.mockResolvedValueOnce(made);
  host.mount.mockResolvedValue(mounted(made));
  await createEmulator(workspace, '/firmware.syx', 'folder', 'Untitled Workspace');
  expect(folderWrites(host)).toEqual([
    asked('folder', '/state/unsaved', expect.objectContaining({ id: created.document.id }), 'snapshot', CARD),
    // and the new workspace's cold boot checkpoint, as its card is the saved one
    asked('folder', '/chosen', expect.objectContaining({ id: made.document.id }), 'snapshot', CARD),
  ]);
});

test('a Save of the mounted card says a checkpoint was saved, and its job logs how long it took', async () => {
  const { workspace, announced, log } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.save();
  expect(announced).toContain('Checkpoint saved.');
  // the write's job logs its end
  expect(log.map((line) => line.text)).toContainEqual(expect.stringMatching(/^Saving checkpoint: done in [\d.]+ s$/));
});

test('Set Up Emulator builds the card into the open workspace, starts it and switches to the emulator; Save then writes the section', async () => {
  const { workspace, host, firmware, saved } = setup();
  host.open.mockResolvedValue(bench(saved.root));
  await workspace.open();
  expect(workspace.hasEmulator()).toBe(false);
  const section = emulatorOf(saved.document);
  host.addEmulator.mockResolvedValue({ device: 'fixture', emulator: section });
  await workspace.setUpEmulator();
  expect(host.addEmulator).toHaveBeenCalledWith(saved.root, '/firmware.syx', true, true);
  expect(host.mount).toHaveBeenCalledWith(saved.root, expect.objectContaining({ emulator: section }), undefined);
  expect(firmware.load).toHaveBeenCalledOnce();
  expect(workspace.saved()?.document).toMatchObject({ target: 'emulator', emulator: section });
  expect(workspace.hasEmulator()).toBe(true);
  expect(workspace.card()).toBe('/private/card.img');
  expect(folderWrites(host)).toHaveLength(0); // the card is in the folder; the document waits for Save
  expect(workspace.edited()).toBe(true);
  await workspace.save();
  expect(folderWrites(host)).toEqual([
    asked('folder', saved.root, expect.objectContaining({ target: 'emulator', emulator: section }), 'snapshot', CARD),
  ]);
  expect(workspace.edited()).toBe(false);
  // a workspace that has the emulator does not set it up again
  host.addEmulator.mockClear();
  workspace.act({ kind: 'setUpEmulator' }, workspace.setUpEmulator);
  expect(host.addEmulator).not.toHaveBeenCalled();
});

test('a capture context names the target and has no checkpoint on hardware', async () => {
  const { workspace, setTarget } = setup();
  await workspace.open();
  setTarget({ kind: 'midi', port: 'USB' });
  expect(workspace.captureContext('hardware')).toEqual({
    id: 'fixture',
    saved_checkpoint: null,
    working_card: false,
    target: 'hardware',
  });
  expect(workspace.captureContext('emulator')).toBeUndefined(); // no card mounted
});

test("opening selects the workspace's own target and writes nothing", async () => {
  const device = setup();
  device.host.open.mockResolvedValue(bench());
  await device.workspace.open();
  expect(device.selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'USB' });
  device.setDeviceId('fixture');
  await Promise.resolve();
  expect(device.workspace.edited()).toBe(false);
  expect(folderWrites(device.host)).toHaveLength(0);

  const emulator = setup();
  emulator.setTarget({ kind: 'midi', port: 'USB' });
  emulator.setDeviceId('fixture');
  await emulator.workspace.open();
  await Promise.resolve();
  expect(emulator.selectTarget).toHaveBeenCalledExactlyOnceWith({ kind: 'emulator' });
  expect(emulator.workspace.edited()).toBe(false);
  expect(folderWrites(emulator.host)).toHaveLength(0);
});

test('a failed Set Up Emulator start shows the start-failure notice and leaves the document as it is', async () => {
  const { workspace, host, firmware, saved } = setup();
  host.open.mockResolvedValue(bench(saved.root));
  await workspace.open();
  host.addEmulator.mockResolvedValue({ device: 'fixture', emulator: emulatorOf(saved.document) });
  firmware.load.mockResolvedValue({ kind: 'refused', reason: undefined });
  await workspace.setUpEmulator();
  expect(workspace.error()?.text).toBe('Start failed. See the Log.');
  expect(workspace.saved()?.document.target).toBe('hardware'); // the switch comes after a good start
  expect(workspace.card()).toBeUndefined();
});

test('work in the working folder that is newer than the saved workspace is offered on open and read only when restored; Restore makes it the current document, still to be saved', async () => {
  const { workspace, host, saved } = setup();
  const working = { ...saved.document, name: 'Edited before the crash' };
  host.open.mockResolvedValue({ ...saved, recovery: found() });
  host.restoreRecovery.mockResolvedValue(working);
  await workspace.open();
  expect(host.restoreRecovery, 'the working document is not read for an offer').not.toHaveBeenCalled();
  expect(workspace.recovered()).toBe(true);
  expect(workspace.edited()).toBe(false);
  await workspace.restoreRecovery();
  expect(host.restoreRecovery).toHaveBeenCalledExactlyOnceWith(saved.root, saved.document.id);
  expect(workspace.name()).toBe('Edited before the crash');
  expect(workspace.edited()).toBe(true);
  expect(workspace.recovered()).toBe(false);
  expect(folderWrites(host)).toHaveLength(0);
});

test('Discard of the offer deletes the working folder; work older than the saved workspace is deleted unasked', async () => {
  const { workspace, host, saved } = setup();
  host.open.mockResolvedValue({ ...saved, recovery: found() });
  await workspace.open();
  await workspace.discardRecovery();
  expect(host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
  expect(workspace.recovered()).toBe(false);

  const next = setup();
  next.host.open.mockResolvedValue({ ...saved, recovery: found({ recoveredMs: 500 }) });
  await next.workspace.open();
  expect(next.workspace.recovered()).toBe(false);
  expect(next.host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
});

test('a saved workspace copies its edits to the recovery copy a few seconds after the last edit, and Save and a discarding Close delete the copy', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, saved } = setup();
  await workspace.open();
  workspace.setName('One');
  await vi.advanceTimersByTimeAsync(3000);
  workspace.setName('Two'); // the wait starts again
  await vi.advanceTimersByTimeAsync(3000);
  expect(recoveryWrites(host)).toHaveLength(0);
  await vi.advanceTimersByTimeAsync(1000);
  expect(recoveryWrites(host)).toEqual([
    asked('working', saved.root, expect.objectContaining({ name: 'Two' }), 'none'),
  ]);
  expect(folderWrites(host), 'the folder is written only by Save').toHaveLength(0);

  await workspace.save();
  expect(folderWrites(host)).toHaveLength(1);
  expect(host.discardRecovery).toHaveBeenCalledWith(saved.document.id);

  host.discardRecovery.mockClear();
  workspace.setName('Three');
  await workspace.close();
  expect(host.discardRecovery).toHaveBeenCalledWith(saved.document.id);
  await vi.advanceTimersByTimeAsync(10_000);
  expect(recoveryWrites(host)).toHaveLength(1); // nothing is written for a closed workspace
});

test('Save As hands the layout of the old workspace id to the copy, before the copy becomes the open workspace', async () => {
  const adopt = vi.fn<(from: string, to: string) => void>();
  const { workspace, saved } = setup({ layout: { adopt } });
  await workspace.open();
  await workspace.start();
  adopt.mockImplementation(() => expect(workspace.saved()?.root).toBe(saved.root));
  await workspace.saveAs();
  expect(adopt).toHaveBeenCalledExactlyOnceWith(saved.document.id, workspace.saved()?.document.id);
  expect(workspace.saved()?.root).toBe('/chosen');
});

test('New Workspace without saving is the unsaved workspace with a new card', async () => {
  const { workspace, host } = setup({ loaded: false });
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue(mounted(created));
  await createEmulator(workspace, '/firmware.syx', 'slot', 'Untitled Workspace');
  expect(host.createUnsaved).toHaveBeenCalledWith(expect.objectContaining({ firmware: '/firmware.syx' }));
  expect(host.createUnsaved.mock.calls[0]![0].card).toBeUndefined();
  expect(host.pick).not.toHaveBeenCalled();
  expect(workspace.card()).toBe('/private/card.img');
});

test('Select Target identifies the device inside the command: on a port with no answer the app target changes, the document does not, and the line says so', async () => {
  const { workspace, hardware, selectTarget, notices } = setup();
  await workspace.open();
  hardware.read.mockRejectedValue(new Error('no answer'));
  expect(await workspace.pickTarget({ kind: 'midi', port: 'USB' })).toBe(true);
  expect(selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'USB' });
  expect(workspace.saved()?.document.target).toBe('emulator');
  expect(notices.list()).toMatchObject([
    { tone: 'warn', text: 'No device answered on USB. The workspace keeps its target.' },
  ]);
});

test('a device that connects is recorded as last seen without an edit; another model, an emulator workspace and a disconnect record nothing', async () => {
  const device = setup();
  device.host.open.mockResolvedValue(bench());
  await device.workspace.open();
  device.setDeviceId('fixture');
  const seen = await when(() => device.workspace.saved()?.document.hardware?.lastSeen);
  expect(seen).toEqual({ os: '1.12', runtime: '0.5.2', imageId: 'ab12', at: '2026-12-04T10:00:00.000Z' });
  expect(device.workspace.edited(), 'a fact of the device, written with the next save').toBe(false);
  expect(folderWrites(device.host)).toHaveLength(0);
  device.setDeviceId(undefined);
  expect(device.workspace.saved()?.document.target).toBe('hardware');

  const other = setup();
  other.host.open.mockResolvedValue(bench());
  await other.workspace.open();
  other.setDeviceId('another-model');
  expect(other.hardware.read, 'the model is compared before the device is asked').not.toHaveBeenCalled();
  expect(other.workspace.saved()?.document.hardware?.lastSeen).toBeUndefined();

  const emulator = setup();
  await emulator.workspace.open();
  emulator.setTarget({ kind: 'midi', port: 'USB' });
  emulator.setDeviceId('fixture');
  expect(emulator.hardware.read).not.toHaveBeenCalled();
  expect(emulator.workspace.saved()?.document.target).toBe('emulator');
});

test('the New Workspace dialog is open while the question is pending, and its dismissal closes it and ends the command', async () => {
  const { workspace } = setup();
  expect(workspace.draft()).toBe(false);
  const done = workspace.newWorkspace();
  await dialogOpen(workspace);
  expect(workspace.draft()).toBe(true);
  workspace.dismissDraft();
  expect(await done).toBe(false);
  expect(workspace.draft()).toBe(false);
});

test('Quit enters the quitting state only when it goes through: a failed save stays open, and then nothing writes', async () => {
  const { workspace, host, session } = setup({ choice: 'save' });
  await workspace.open();
  workspace.setName('Changed');
  host.persist.mockRejectedValueOnce(new Error('disk full'));
  expect(await workspace.quit()).toBe('stay');
  expect(session.explain({ kind: 'save' })).toMatchObject({ enabled: true });
  expect(await workspace.quit()).toBe('quit');
  expect(session.explain({ kind: 'save' })).toEqual({ visible: true, enabled: false, reason: 'The app is quitting.' });
});

/** A job that warns and ends when it is cancelled, as a flash that is being sent. */
function sendingJob(jobs: ReturnType<typeof setup>['jobs']) {
  const cancel = vi.fn();
  let end!: () => void;
  const running = jobs.runJob(
    'Flashing firmware',
    { group: 'target', writesFlash: true, cancel: () => (cancel(), end()) },
    (job) => {
      job.warnOnClose?.({ message: 'Being sent.', stay: 'Keep Sending', stop: true });
      return new Promise<void>((resolve) => (end = resolve));
    },
  );
  return { cancel, running, end: () => end() };
}

test('Quit during a flash asks first: Keep Sending leaves the run alone, Quit cancels it and then quits', async () => {
  const { workspace, jobs, confirm, decide } = setup();
  await workspace.open();
  const flash = sendingJob(jobs);

  confirm.mockResolvedValueOnce(false);
  expect(await workspace.quit()).toBe('stay');
  expect(confirm).toHaveBeenLastCalledWith('Being sent.', 'Quit', expect.any(AbortSignal), 'Keep Sending');
  expect(flash.cancel).not.toHaveBeenCalled();
  expect(jobs.jobs().list).toHaveLength(1);

  expect(await workspace.quit()).toBe('quit');
  await flash.running;
  expect(flash.cancel).toHaveBeenCalledOnce();
  expect(jobs.jobs().list).toEqual([]);
  expect(decide).not.toHaveBeenCalled();
});

test('unsaved changes and a flash are one question', async () => {
  const { workspace, jobs, confirm, decide, host } = setup({ choice: 'discard' });
  await workspace.open();
  workspace.setName('Changed');
  const flash = sendingJob(jobs);
  expect(await workspace.quit()).toBe('quit');
  await flash.running;
  expect(decide).toHaveBeenCalledOnce();
  const prompt = decide.mock.calls[0]![0] as { message: string };
  expect(prompt.message).toMatch(/^Being sent\. Save changes to Changed before quitting\?/);
  expect(prompt).toMatchObject({
    save: 'Save and Quit',
    discard: 'Quit Without Saving',
    stay: 'Keep Sending',
  });
  expect(confirm).not.toHaveBeenCalled();
  expect(flash.cancel).toHaveBeenCalledOnce();
  expect(folderWrites(host)).toEqual([]);
});

test('a save that fails keeps the app open and the flash running', async () => {
  const { workspace, jobs, host } = setup({ choice: 'save' });
  await workspace.open();
  workspace.setName('Changed');
  const flash = sendingJob(jobs);
  host.persist.mockRejectedValueOnce(new Error('disk full'));
  expect(await workspace.quit()).toBe('stay');
  expect(flash.cancel).not.toHaveBeenCalled();
  expect(jobs.jobs().list.map((job) => job.label)).toEqual(['Flashing firmware']);
  flash.end();
});

test('the workspace says its emulator is starting from the card mount to the end of the boot, before any controller job shows it', async () => {
  const { workspace, firmware } = setup({ loaded: false });
  await workspace.open();
  expect(workspace.starting()).toBe(false);
  let end!: (result: Extract<LoadResult, { kind: 'running' }>) => void;
  firmware.load.mockReturnValue(new Promise((resolve) => (end = resolve)));
  const starting = workspace.start();
  await vi.waitFor(() => expect(firmware.load).toHaveBeenCalled());
  expect(workspace.starting()).toBe(true);
  end(ranCard());
  await starting;
  expect(workspace.starting()).toBe(false);
});
