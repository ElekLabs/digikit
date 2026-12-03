import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import {
  emulatorOf,
  WorkspaceMountError,
  type SavedWorkspace,
  type WorkspaceHost,
} from '@digi/workbench-core/host/workspace.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { createRoot, createSignal } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import { createWorkspace } from '../src/workspace';
import type { HardwareFacts } from '../src/workspace-decisions';
import { createWorkspaces } from '../src/workspaces';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import type { JobLogLine } from '@digi/workbench-core/jobs/jobs.ts';
import type { WorkspaceBoot } from '../src/emulator/firmware';

function document(root = '/workspaces/demo', name = 'Demo'): SavedWorkspace {
  return {
    root,
    document: {
      schema: 'dk.workspace/3',
      name,
      id: 'fixture',
      device: 'fixture',
      target: 'emulator',
      emulator: {
        firmware: {
          path: '/firmware.syx',
          sha256: 'a'.repeat(64),
          runtime: true,
          dsp: true,
          imageSha256: null,
        },
        restoreCheckpoint: true,
        card: { origin: 'built', checkpoint: null },
      },
      attachments: [{ name: 'old.profile.json', kind: 'capture', path: 'attachments/legacy.capture.json' }],
    },
  };
}

function setup(
  options: {
    loaded?: boolean;
    confirm?: boolean;
    blocked?: () => boolean;
    selectEmulator?: (setTarget: (t: Target) => void) => Promise<void>;
  } = {},
) {
  const saved = document();
  const host = {
    pick: vi.fn<WorkspaceHost['pick']>().mockResolvedValue('/chosen'),
    open: vi.fn<WorkspaceHost['open']>().mockResolvedValue(saved),
    create: vi.fn<WorkspaceHost['create']>().mockResolvedValue(saved),
    mount: vi.fn<WorkspaceHost['mount']>().mockResolvedValue([saved, '/private/card.img']),
    release: vi.fn<WorkspaceHost['release']>().mockResolvedValue(undefined),
    save: vi.fn<WorkspaceHost['save']>().mockResolvedValue(saved),
    saveDsp: vi.fn<WorkspaceHost['saveDsp']>().mockResolvedValue(saved),
    preserve: vi.fn<WorkspaceHost['preserve']>().mockResolvedValue(undefined),
    slotRoot: vi.fn<WorkspaceHost['slotRoot']>().mockResolvedValue('/state/unsaved'),
    createUnsaved: vi
      .fn<WorkspaceHost['createUnsaved']>()
      .mockResolvedValue(document('/state/unsaved', 'Untitled Workspace')),
    digest: vi.fn<WorkspaceHost['digest']>().mockResolvedValue('d1'),
    track: vi.fn<WorkspaceHost['track']>().mockResolvedValue(undefined),
    setRuntime: vi.fn<WorkspaceHost['setRuntime']>().mockResolvedValue(saved),
    setDsp: vi.fn<WorkspaceHost['setDsp']>().mockResolvedValue(saved),
    setTarget: vi.fn<WorkspaceHost['setTarget']>().mockResolvedValue(saved),
    setRestoreCheckpoint: vi.fn<WorkspaceHost['setRestoreCheckpoint']>().mockResolvedValue(saved),
    setLastSeen: vi.fn<WorkspaceHost['setLastSeen']>().mockResolvedValue(saved),
    createHardware: vi.fn<WorkspaceHost['createHardware']>().mockResolvedValue(saved),
    createUnsavedHardware: vi.fn<WorkspaceHost['createUnsavedHardware']>().mockResolvedValue(saved),
    addEmulator: vi.fn<WorkspaceHost['addEmulator']>().mockResolvedValue(saved),
    clearResume: vi.fn<WorkspaceHost['clearResume']>().mockResolvedValue(saved),
    refollow: vi.fn<WorkspaceHost['refollow']>().mockResolvedValue(saved),
    attach: vi.fn<WorkspaceHost['attach']>().mockResolvedValue(saved),
    readCapture: vi.fn<WorkspaceHost['readCapture']>().mockResolvedValue('{}'),
    revealFirmware: vi.fn<WorkspaceHost['revealFirmware']>().mockResolvedValue(undefined),
    openAttachment: vi.fn<WorkspaceHost['openAttachment']>().mockResolvedValue(undefined),
  };
  // a started workspace is a loaded emulator
  let running = options.loaded ?? true;
  const firmware = {
    source: () => ({ path: '/firmware.syx' }),
    emulatorLoaded: () => running,
    defaultRuntime: () => true,
    defaultDsp: () => true,
    defaultRestore: () => true,
    bootWorkspace: vi.fn<(pin: WorkspaceBoot) => Promise<boolean>>().mockImplementation(async () => {
      running = true;
      return true;
    }),
    setWorkspaceRuntime: vi.fn().mockResolvedValue(undefined),
    setWorkspaceDsp: vi.fn().mockResolvedValue(undefined),
    setWorkspaceFollow: vi.fn(),
    updateWorkspaceBuild: vi.fn(),
    closeWorkspace: vi.fn().mockResolvedValue(undefined),
  };
  const storage = memoryKeyValue();
  const openCapture = vi.fn(async (file: Pick<File, 'name' | 'text'>) => {
    await file.text();
  });
  const confirm = vi.fn().mockResolvedValue(options.confirm ?? true);
  const workspaces = createWorkspaces({ storage, host });
  const selectTarget = vi.fn(async () => {});
  const hardware = {
    read: vi.fn<(port?: string) => Promise<HardwareFacts>>().mockResolvedValue({
      model: 'fixture',
      os: '1.12',
      runtime: '0.5.2',
      imageId: 'ab12',
    }),
  };
  const [target, setTarget] = createSignal<Target>({ kind: 'emulator' });
  const [deviceId, setDeviceId] = createSignal<string | undefined>(undefined);
  const log: JobLogLine[] = [];
  const announced: string[] = [];
  const jobs = createJobs((line) => log.push(line));
  const workspace = createRoot((dispose) => {
    onTestFinished(dispose);
    return createWorkspace({
      target: { current: target, device: deviceId },
      host,
      firmware,
      workspaces,
      jobs,
      logJob: (line) => log.push(line),
      announce: (text) => announced.push(text),
      selectTarget,
      openCapture,
      confirm,
      pickFirmware: vi.fn().mockResolvedValue('/firmware.syx'),
      blocked: options.blocked ?? (() => false),
      hardware,
      selectEmulator: () => options.selectEmulator?.(setTarget) ?? Promise.resolve(),
      clearCapture: () => {},
    });
  });
  return {
    saved,
    workspace,
    host,
    firmware,
    log,
    announced,
    jobs,
    openCapture,
    confirm,
    storage,
    workspaces,
    selectTarget,
    setTarget,
    setDeviceId,
    hardware,
  };
}

test('first Save As checkpoints the regular card into Untitled Workspace without replacing the mount', async () => {
  const { workspace, host, firmware } = setup();
  expect(workspace.name()).toBe('Untitled Workspace');
  await workspace.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ name: 'Untitled Workspace', source: 'live' }));
  expect(workspace.saved()).toBeDefined();
  expect(firmware.bootWorkspace).not.toHaveBeenCalled();
  expect(workspace.card()).toBeUndefined();
});

test('a saved workspace and its legacy capture open while offline, then Start mounts the card', async () => {
  const { workspace, saved, openCapture, host, firmware } = setup({ loaded: false });
  await workspace.open();
  await workspace.openAttachment(saved.document.attachments[0]!);
  expect(openCapture).toHaveBeenCalledWith(expect.objectContaining({ name: 'old.profile.json' }));
  expect(host.readCapture).toHaveBeenCalledWith(saved.root, 'attachments/legacy.capture.json');
  expect(firmware.bootWorkspace).not.toHaveBeenCalled();
  await workspace.start();
  await workspace.save();
  expect(host.save).toHaveBeenLastCalledWith(saved.root, '/private/card.img', saved.document.name, { resume: true });
});

test('a failed save keeps the active workspace, then Save As redirects future saves to the fork', async () => {
  const { workspace, host, saved, log } = setup();
  await workspace.open();
  await workspace.start();
  host.save.mockRejectedValueOnce(new Error('disk full'));
  await workspace.save();
  expect(workspace.saved()).toEqual(saved);
  expect(log.filter((line) => line.level === 'error')).toEqual([expect.objectContaining({ detail: 'disk full' })]);
  expect(workspace.error()).toBeUndefined();
  const copy = document('/workspaces/copy', 'Demo Copy');
  host.create.mockResolvedValueOnce(copy);
  await workspace.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ fork: saved.root, card: '/private/card.img' }));
  await workspace.save();
  expect(host.save).toHaveBeenLastCalledWith(copy.root, '/private/card.img', copy.document.name, { resume: true });
});

test('closing or reverting a working card respects the discard choice', async () => {
  const { workspace, firmware, confirm } = setup({ confirm: false });
  await workspace.open();
  await workspace.start();
  await workspace.close();
  await workspace.revert();
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(confirm).toHaveBeenCalledTimes(2);
  expect(workspace.card()).toBe('/private/card.img');
});

test('saving a DSP selection leaves the working card and the draft name alone', async () => {
  const { workspace, host, saved, firmware } = setup();
  await workspace.open();
  await workspace.start();
  workspace.setName('Draft name');
  const dsp = { module: 'some/fx', reportFolder: `dsp/${'a'.repeat(64)}` };
  const update = { ...saved, document: { ...saved.document, dsp } };
  host.saveDsp.mockResolvedValueOnce(update);
  const source = { folder: '/picked/report', sha256: 'b'.repeat(64) };
  await workspace.saveDsp(dsp.module, source);
  expect(host.saveDsp).toHaveBeenCalledWith(saved.root, dsp.module, source);
  expect(host.save).not.toHaveBeenCalled();
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(workspace.saved()?.document.dsp).toEqual(dsp);
  expect(workspace.name()).toBe('Draft name');
  expect(workspace.card()).toBe('/private/card.img');

  host.open.mockResolvedValueOnce({ ...update, root: '/moved/demo' });
  await workspace.open('/moved/demo');
  expect(workspace.dspWorkspace()?.document.dsp).toEqual(dsp);
  expect(workspace.dspWorkspace()?.root).toBe('/moved/demo');
});

const slot = (checkpoint: string | null = null) => {
  const doc = document('/state/unsaved', 'Untitled Workspace');
  const emulator = emulatorOf(doc.document);
  return { ...doc, document: { ...doc.document, emulator: { ...emulator, card: { ...emulator.card, checkpoint } } } };
};

test('a firmware makes a new unsaved workspace: a fresh card is mounted as fresh and the host tracks it for quit', async () => {
  const { workspace, host, firmware } = setup({ loaded: false });
  await workspace.startup({ syx: '/fw.syx', card: '/card.img', runtime: false }, false);
  expect(host.createUnsaved).toHaveBeenCalledWith({
    firmware: '/fw.syx',
    card: '/card.img',
    runtime: false,
    dsp: true,
  });
  const pin = firmware.bootWorkspace.mock.calls[0]![0];
  expect(pin).toMatchObject({ card: '/private/card.img', fresh: true });
  expect(host.track).toHaveBeenLastCalledWith(null, null);
});

test('the checkpoint after the defaults saves the card and the workspace keeps the saved document', async () => {
  const { workspace, host, firmware } = setup();
  const created = slot();
  const checkpointed = slot('c'.repeat(64));
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  host.save.mockResolvedValue(checkpointed);
  firmware.bootWorkspace.mockImplementation(async (pin) => {
    await pin.checkpoint?.();
    return true;
  });
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', 'Untitled Workspace');
  expect(workspace.saved()).toBe(checkpointed);
  expect(host.track).toHaveBeenLastCalledWith('/state/unsaved', '/private/card.img');
});

test('a used card is mounted as not fresh', async () => {
  const { workspace, host, firmware } = setup();
  const used = slot('c'.repeat(64));
  host.open.mockResolvedValue(used);
  host.mount.mockResolvedValue([used, '/private/card.img']);
  await workspace.open('/state/unsaved');
  await workspace.start();
  expect(firmware.bootWorkspace.mock.calls[0]![0].fresh).toBe(false);
});

test('a new firmware asks first only when the slot card changed since its checkpoint, or since it started when there is none', async () => {
  const { workspace, host, confirm, firmware } = setup({ confirm: false });
  const created = slot('c'.repeat(64));
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  host.digest.mockResolvedValue('c'.repeat(64));
  await workspace.newFromFirmware({ path: '/one.syx' });
  expect(confirm).not.toHaveBeenCalled();
  expect(await workspace.newFromFirmware({ path: '/two.syx' })).toBe(true);
  expect(confirm).not.toHaveBeenCalled();
  host.digest.mockResolvedValue('e'.repeat(64));
  host.createUnsaved.mockClear();
  expect(await workspace.newFromFirmware({ path: '/three.syx' })).toBe(false);
  expect(confirm).toHaveBeenCalledOnce();
  expect(host.createUnsaved).not.toHaveBeenCalled();
  expect(firmware.closeWorkspace).toHaveBeenCalledTimes(1);

  // no checkpoint yet: the card as it started is the reference, so an untouched card is not a change
  const fresh = setup({ confirm: false });
  fresh.host.createUnsaved.mockResolvedValue(slot());
  fresh.host.mount.mockResolvedValue([slot(), '/private/card.img']);
  fresh.host.digest.mockResolvedValue('d1');
  await fresh.workspace.newFromFirmware({ path: '/one.syx' });
  expect(await fresh.workspace.newFromFirmware({ path: '/two.syx' })).toBe(true);
  expect(fresh.confirm).not.toHaveBeenCalled();
  fresh.host.digest.mockResolvedValue('d2');
  expect(await fresh.workspace.newFromFirmware({ path: '/three.syx' })).toBe(false);
  expect(fresh.confirm).toHaveBeenCalledOnce();
});

test('a card the user imported, or a used one, gets no defaults; the card the app built gets them once', async () => {
  const { workspace, host, firmware } = setup();
  const built0 = slot();
  const emulator = emulatorOf(built0.document);
  const imported = {
    ...built0,
    document: {
      ...built0.document,
      emulator: { ...emulator, card: { ...emulator.card, origin: 'imported' as const } },
    },
  };
  host.createUnsaved.mockResolvedValue(imported);
  host.mount.mockResolvedValue([imported, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx', card: '/card.img' });
  expect(firmware.bootWorkspace.mock.calls[0]![0].fresh).toBe(false);
  const built = slot();
  host.createUnsaved.mockResolvedValue(built);
  host.mount.mockResolvedValue([built, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(firmware.bootWorkspace.mock.calls[1]![0].fresh).toBe(true);
  // the same built card once it has a checkpoint
  const used = slot('c'.repeat(64));
  host.mount.mockResolvedValue([used, '/private/card.img']);
  host.createUnsaved.mockResolvedValue(used);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(firmware.bootWorkspace.mock.calls[2]![0].fresh).toBe(false);
});

test('a new unsaved workspace that cannot be built leaves the old one running and the app attached to it', async () => {
  const { workspace, host, firmware, log } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValueOnce(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/one.syx' });
  host.track.mockClear();
  host.createUnsaved.mockRejectedValueOnce(new Error('not a supported firmware image'));
  host.digest.mockResolvedValue('d1');
  expect(await workspace.newFromFirmware({ path: '/bad.syx' })).toBe(false);
  expect(log.filter((line) => line.level === 'error')).toEqual([
    expect.objectContaining({ detail: 'not a supported firmware image' }),
  ]);
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(host.track).not.toHaveBeenCalled();
  expect(workspace.card()).toBe('/private/card.img');
  expect(workspace.saved()).toBe(created);
});

test('the unsaved workspace follows its firmware file and a saved one pins it', async () => {
  const { workspace, host, firmware, saved } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  const follow = firmware.bootWorkspace.mock.calls[0]![0].follow;
  expect(follow).toBeDefined();
  const followed = {
    ...created,
    document: {
      ...created.document,
      emulator: {
        ...emulatorOf(created.document),
        firmware: { ...emulatorOf(created.document).firmware, sha256: 'f'.repeat(64) },
      },
    },
  };
  host.refollow.mockResolvedValue(followed);
  expect(await follow!()).toEqual({ sourceSha256: 'f'.repeat(64) });
  expect(host.refollow).toHaveBeenCalledWith('/state/unsaved');
  expect(workspace.saved()).toBe(followed);

  host.mount.mockResolvedValue([saved, '/private/card.img']);
  await workspace.open('/workspaces/demo');
  await workspace.start();
  expect(firmware.bootWorkspace.mock.calls[1]![0].follow).toBeUndefined();

  // Save As of the unsaved workspace makes a pinned copy: it stops following and the quit checkpoint is the copy's
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.create.mockResolvedValueOnce(document('/workspaces/copy', 'Copy'));
  await workspace.saveAs();
  expect(firmware.setWorkspaceFollow).toHaveBeenCalledWith(undefined);
  expect(host.track).toHaveBeenLastCalledWith(null, null);
});

test('the unsaved workspace is checkpointed every two minutes when its card changed, and not while a job holds the emulator', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  let jobHoldsEmulator = false;
  const { workspace, host } = setup({ blocked: () => jobHoldsEmulator });
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.save.mockClear();
  const tick = () => vi.advanceTimersByTimeAsync(120_000);

  await tick();
  expect(host.save).not.toHaveBeenCalled(); // the card is as it started
  host.digest.mockResolvedValue('d2');
  jobHoldsEmulator = true;
  await tick();
  expect(host.save).not.toHaveBeenCalled();
  jobHoldsEmulator = false;
  await vi.advanceTimersByTimeAsync(119_000);
  expect(host.save).not.toHaveBeenCalled(); // not before the interval
  await vi.advanceTimersByTimeAsync(1000);
  expect(host.save).toHaveBeenCalledExactlyOnceWith('/state/unsaved', '/private/card.img', 'Untitled Workspace');
});

test('a saved workspace is not autosaved', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host } = setup();
  await workspace.open();
  await workspace.start();
  host.digest.mockResolvedValue('d2');
  await vi.advanceTimersByTimeAsync(600_000);
  expect(host.save).not.toHaveBeenCalled();
});

test('leaving the unsaved slot for another workspace checkpoints its card, and the slot is not a recent', async () => {
  const { workspace, host, workspaces } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(workspaces.recent()).toEqual([]);
  await workspace.open('/workspaces/demo');
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', 'Untitled Workspace', {
    resume: true,
  });
  expect(workspaces.recent().map((r) => r.root)).toEqual(['/workspaces/demo']);
});

test('the Runtime tick on an open workspace writes the document and restarts the workspace', async () => {
  const { workspace, host, firmware, saved } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.setRuntime(false);
  expect(host.setRuntime).toHaveBeenCalledWith(saved.root, false);
  expect(firmware.setWorkspaceRuntime).toHaveBeenCalledWith(false);
});

test('the start follows the plan: the last workspace opens and starts, a device workspace only selects its device', async () => {
  const device = { ...slot('c'.repeat(64)), root: '/workspaces/dev' };
  device.document = {
    ...device.document,
    device: registry.runtimeIds[0]!,
    target: 'hardware',
    hardware: { port: 'Digitone II' },
  };
  const { workspace, host, firmware, selectTarget, storage } = setup();
  await workspace.startup({ syx: null, card: null, runtime: null }, true);
  expect(firmware.bootWorkspace).not.toHaveBeenCalled(); // no last workspace: idle
  storage.set('digikit.workspaces.last', '/workspaces/demo');
  await workspace.startup({ syx: null, card: null, runtime: null }, false);
  expect(host.open).not.toHaveBeenCalled(); // Auto-load is off
  await workspace.startup({ syx: null, card: null, runtime: null }, true);
  expect(firmware.bootWorkspace).toHaveBeenCalledOnce();
  host.open.mockResolvedValue(device);
  storage.set('digikit.workspaces.last', '/workspaces/dev');
  await workspace.startup({ syx: null, card: null, runtime: null }, true);
  expect(firmware.bootWorkspace).toHaveBeenCalledOnce();
  expect(selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'Digitone II' });
});

test('the DSP tick on an open workspace writes the document and restarts the workspace', async () => {
  const { workspace, host, firmware, saved } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.setDsp(false);
  expect(host.setDsp).toHaveBeenCalledWith(saved.root, false);
  expect(firmware.setWorkspaceDsp).toHaveBeenCalledWith(false);
});

test('the target the user selects with a workspace open is written to it; the workspace moving the target itself is not', async () => {
  const { workspace, host, setTarget, setDeviceId, saved } = setup({
    selectEmulator: async (set) => set({ kind: 'emulator' }),
  });
  setTarget({ kind: 'midi', port: 'USB' });
  await Promise.resolve();
  expect(host.setTarget).not.toHaveBeenCalled(); // no workspace open
  await workspace.open();
  setTarget({ kind: 'emulator' });
  setTarget({ kind: 'midi', port: 'Port' });
  expect(host.setTarget).not.toHaveBeenCalled(); // the device id is not known yet: the previous target stays
  setDeviceId('fixture');
  expect(host.setTarget).toHaveBeenCalledExactlyOnceWith(saved.root, 'hardware', 'Port');
  host.setTarget.mockClear();
  await workspace.start(); // selects the emulator itself
  expect(host.setTarget).not.toHaveBeenCalled();
});

/** The document of a workspace whose last save also saved the running state. */
function resumed(root = '/workspaces/demo'): SavedWorkspace {
  const base = document(root);
  const checkpoint = 'c'.repeat(64);
  return {
    root,
    document: {
      ...base.document,
      emulator: {
        ...emulatorOf(base.document),
        card: { ...emulatorOf(base.document).card, checkpoint },
        resume: { overlay: checkpoint, token: 't'.repeat(32), main: 'm'.repeat(64), core: 'core', savedMs: 1 },
      },
    },
  };
}

test('Save, and leaving the slot by a switch, close or new workspace, ask for the running state; the autosave never does', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  host.save.mockResolvedValue(created);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.save.mockClear();
  host.digest.mockResolvedValue('d2');
  await vi.advanceTimersByTimeAsync(120_000);
  expect(host.save, 'the autosave is the overlay alone').toHaveBeenCalledExactlyOnceWith(
    '/state/unsaved',
    '/private/card.img',
    'Untitled Workspace',
  );
  host.save.mockClear();
  await workspace.save();
  expect(host.save).toHaveBeenCalledExactlyOnceWith('/state/unsaved', '/private/card.img', 'Untitled Workspace', {
    resume: true,
  });
  host.save.mockClear();
  await workspace.close();
  expect(host.save).toHaveBeenCalledExactlyOnceWith('/state/unsaved', '/private/card.img', 'Untitled Workspace', {
    resume: true,
  });
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.save.mockClear();
  await workspace.newWorkspace();
  expect(host.save).toHaveBeenCalledExactlyOnceWith('/state/unsaved', '/private/card.img', 'Untitled Workspace', {
    resume: true,
  });
});

test('a Save of the mounted card says a checkpoint was saved', async () => {
  const { workspace, announced, log } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.save();
  expect(announced).toContain('Checkpoint saved.');
  expect(log.map((line) => line.text)).toContain('Checkpoint saved.');
});

test('the boot of a workspace reads the document as it is at that open, for the Log line', async () => {
  const { workspace, host, firmware } = setup();
  host.open.mockResolvedValue(resumed());
  host.mount.mockResolvedValue([resumed(), '/private/card.img']);
  await workspace.open('/workspaces/demo');
  await workspace.start();
  const facts = firmware.bootWorkspace.mock.calls[0]![0].resume!;
  expect(facts()?.resume?.token).toBe('t'.repeat(32));
  host.save.mockResolvedValue({
    ...resumed(),
    document: { ...resumed().document, emulator: { ...emulatorOf(resumed().document), resume: undefined } },
  });
  await workspace.save();
  expect(facts()?.resume).toBeNull();
});

test("dropping the resume record of the open workspace is the host's and the workspace takes its document", async () => {
  const { workspace, host, firmware } = setup();
  host.open.mockResolvedValue(resumed());
  host.mount.mockResolvedValue([resumed(), '/private/card.img']);
  const cleared = {
    ...resumed(),
    document: { ...resumed().document, emulator: { ...emulatorOf(resumed().document), resume: undefined } },
  };
  host.clearResume.mockResolvedValue(cleared);
  await workspace.open('/workspaces/demo');
  await workspace.start();
  await firmware.bootWorkspace.mock.calls[0]![0].dropResume!();
  expect(host.clearResume).toHaveBeenCalledExactlyOnceWith('/workspaces/demo');
  expect(workspace.saved()?.document.emulator?.resume).toBeUndefined();
});

test('Choose file is one job from the first moment: its steps show in order, a slow step already shows', async () => {
  const { workspace, host, firmware, jobs, log } = setup();
  const created = slot();
  let finish!: (value: SavedWorkspace) => void;
  host.createUnsaved.mockReturnValue(new Promise((resolve) => (finish = resolve)));
  host.mount.mockResolvedValue([created, '/private/card.img']);
  const done = workspace.newFromFirmware({ path: '/fw/Chosen_OS1.syx' });
  await vi.waitFor(() => expect(jobs.currentJob()?.detail).toBe('Building card…'));
  expect(jobs.currentJob()?.label).toBe('Opening Chosen_OS1.syx');
  finish(created);
  await done;
  const steps = log.map((line) => line.text).filter((text) => !text.endsWith(' s'));
  expect(steps).toEqual([
    'Opening Chosen_OS1.syx',
    'Checking the current workspace…',
    'Building card…',
    'Closing the previous workspace…',
    'Mounting card…',
    'Loading firmware.syx…',
    'Working card mounted. Save to write a checkpoint.',
  ]);
  expect(log.filter((line) => line.text.endsWith(' s'))).toHaveLength(5);
  expect(firmware.bootWorkspace).toHaveBeenCalledOnce();
  expect(jobs.currentJob()).toBeUndefined();
});

test('a start that fails offers Locate Firmware only when the firmware file is missing', async () => {
  const { workspace, host, firmware } = setup();
  await workspace.open();
  host.mount.mockRejectedValueOnce(new WorkspaceMountError('firmware-missing', 'the file is gone'));
  await workspace.start();
  expect(workspace.error()?.action).toBe('locate-firmware');
  firmware.bootWorkspace.mockResolvedValueOnce(false);
  await workspace.start();
  expect(workspace.error()).toEqual({ message: 'Start failed. See the Log.', action: 'show-log' });
  await workspace.start();
  expect(workspace.error()).toBeUndefined();
});

/** A workspace for a device alone: no emulator section. */
function bench(root = '/workspaces/bench'): SavedWorkspace {
  const { emulator: _emulator, ...rest } = document(root).document;
  return { root, document: { ...rest, target: 'hardware', hardware: { port: 'USB' } } };
}

/** The host's `setTarget` as the Rust document does it: the target changes, both sections stay. */
function followTarget(host: ReturnType<typeof setup>['host'], base: SavedWorkspace) {
  let current = base.document;
  host.setTarget.mockImplementation(async (root, target, port) => {
    current = { ...current, target, hardware: { ...current.hardware, port: port ?? current.hardware?.port ?? 'USB' } };
    return { root, document: current };
  });
  host.setLastSeen.mockImplementation(async (root, lastSeen) => {
    current = { ...current, hardware: { port: current.hardware?.port ?? 'USB', lastSeen } };
    return { root, document: current };
  });
}

test('a switch to hardware and back leaves the emulator and its card running and records each target', async () => {
  const { workspace, host, firmware, setTarget, setDeviceId, saved } = setup();
  followTarget(host, saved);
  await workspace.open();
  await workspace.start();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  await vi.waitFor(() => expect(workspace.saved()?.document.target).toBe('hardware'));
  expect(host.setTarget).toHaveBeenLastCalledWith(saved.root, 'hardware', 'USB');
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(workspace.card()).toBe('/private/card.img');
  expect(workspace.hasEmulator()).toBe(true);
  setTarget({ kind: 'emulator' });
  setDeviceId(undefined);
  await vi.waitFor(() => expect(workspace.saved()?.document.target).toBe('emulator'));
  expect(host.setTarget).toHaveBeenLastCalledWith(saved.root, 'emulator', undefined);
  expect(workspace.saved()?.document.hardware?.port).toBe('USB');
  expect(workspace.card()).toBe('/private/card.img');
});

test('Save on hardware writes the document, and the mounted card with its running state; a hardware workspace saves no card', async () => {
  const { workspace, host, setTarget, setDeviceId, saved, log } = setup();
  followTarget(host, saved);
  await workspace.open();
  await workspace.start();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  await vi.waitFor(() => expect(workspace.saved()?.document.target).toBe('hardware'));
  await workspace.save();
  expect(host.save).toHaveBeenLastCalledWith(saved.root, '/private/card.img', saved.document.name, { resume: true });
  expect(log.filter((line) => line.level === 'error')).toEqual([]);

  const only = setup();
  only.host.open.mockResolvedValue(bench());
  only.host.save.mockResolvedValue(bench());
  await only.workspace.open();
  expect(only.workspace.card()).toBeUndefined();
  await only.workspace.save();
  expect(only.host.save).toHaveBeenLastCalledWith('/workspaces/bench', undefined, 'Demo');
  expect(only.log.filter((line) => line.level === 'error')).toEqual([]);
  // nothing here asks for an emulator: start and revert do nothing, and no error comes up
  await only.workspace.start();
  await only.workspace.revert();
  expect(only.host.mount).not.toHaveBeenCalled();
  expect(only.workspace.error()).toBeUndefined();
});

test('a new hardware workspace takes the model of the identified device, in a folder or in the unsaved slot', async () => {
  const { workspace, host, hardware } = setup();
  const made = bench('/chosen');
  host.createHardware.mockResolvedValue(made);
  await workspace.createHardware('USB', 'folder');
  expect(hardware.read).toHaveBeenCalledWith('USB');
  expect(host.createHardware).toHaveBeenCalledWith('/chosen', 'Untitled Workspace', 'fixture', 'USB');
  expect(workspace.saved()).toBe(made);
  expect(workspace.card()).toBeUndefined();

  const slotted = bench('/state/unsaved');
  host.createUnsavedHardware.mockResolvedValue(slotted);
  await workspace.createHardware('USB', 'slot');
  expect(host.createUnsavedHardware).toHaveBeenCalledWith('fixture', 'USB');
  expect(workspace.saved()).toBe(slotted);

  // a device that does not answer makes no workspace
  host.createHardware.mockClear();
  hardware.read.mockRejectedValueOnce(new Error('no answer'));
  await workspace.createHardware('USB', 'folder');
  expect(host.createHardware).not.toHaveBeenCalled();
});

test('Set Up Emulator builds the card into the open workspace, starts it and switches to the emulator', async () => {
  const { workspace, host, firmware, saved } = setup();
  host.open.mockResolvedValue(bench(saved.root));
  await workspace.open();
  expect(workspace.hasEmulator()).toBe(false);
  host.addEmulator.mockResolvedValue(saved);
  host.setTarget.mockResolvedValue(saved);
  await workspace.setUpEmulator();
  expect(host.addEmulator).toHaveBeenCalledWith(saved.root, '/firmware.syx', true, true);
  expect(host.mount).toHaveBeenCalledWith(saved.root, undefined);
  expect(firmware.bootWorkspace).toHaveBeenCalledOnce();
  expect(host.setTarget).toHaveBeenLastCalledWith(saved.root, 'emulator');
  expect(workspace.hasEmulator()).toBe(true);
  expect(workspace.card()).toBe('/private/card.img');
  // a workspace that has the emulator does not set it up again
  host.addEmulator.mockClear();
  await workspace.setUpEmulator();
  expect(host.addEmulator).not.toHaveBeenCalled();
});

test('a connected device of the workspace model is recorded; another model is not, and the Target menu warns', async () => {
  const { workspace, host, setTarget, setDeviceId, hardware } = setup();
  host.open.mockResolvedValue(bench());
  host.setLastSeen.mockImplementation(async (root, seen) => ({
    root,
    document: { ...bench().document, hardware: { port: 'USB', lastSeen: seen } },
  }));
  await workspace.open();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  await vi.waitFor(() => expect(host.setLastSeen).toHaveBeenCalledOnce());
  expect(host.setLastSeen).toHaveBeenCalledWith(
    '/workspaces/bench',
    expect.objectContaining({ os: '1.12', runtime: '0.5.2', imageId: 'ab12' }),
  );
  await vi.waitFor(() => expect(workspace.hardwareDetail()).toBe('OS 1.12 · Runtime 0.5.2'));
  expect(workspace.warning()).toBeUndefined();

  const other = setup();
  other.host.open.mockResolvedValue(bench());
  await other.workspace.open();
  other.setTarget({ kind: 'midi', port: 'USB' });
  other.setDeviceId('another');
  await Promise.resolve();
  expect(other.workspace.warning()).toBe('Workspace is for FIXTURE.');
  await Promise.resolve();
  expect(other.hardware.read).not.toHaveBeenCalled();
  expect(other.host.setLastSeen).not.toHaveBeenCalled();
  expect(hardware.read).toHaveBeenCalledOnce();
});

test('an attachment carries the target it came from, and a capture context names the target and has no checkpoint on hardware', async () => {
  const { workspace, host, setTarget, saved } = setup();
  await workspace.open();
  await workspace.attach();
  expect(host.attach).toHaveBeenLastCalledWith(saved.root, '/chosen', 'emulator');
  setTarget({ kind: 'midi', port: 'USB' });
  await workspace.attach();
  expect(host.attach).toHaveBeenLastCalledWith(saved.root, '/chosen', 'hardware');
  expect(workspace.captureContext('hardware')).toEqual({
    id: 'fixture',
    saved_checkpoint: null,
    working_card: false,
    target: 'hardware',
  });
  expect(workspace.captureContext('emulator')).toBeUndefined(); // no card mounted
});

test("the restore choice is the open workspace's, and a new workspace takes the app default", async () => {
  const { workspace, host, saved } = setup();
  await workspace.open();
  expect(workspace.restoreCheckpoint()).toBe(true);
  host.setRestoreCheckpoint.mockResolvedValue({
    ...saved,
    document: { ...saved.document, emulator: { ...emulatorOf(saved.document), restoreCheckpoint: false } },
  });
  await workspace.setRestoreCheckpoint(false);
  expect(host.setRestoreCheckpoint).toHaveBeenCalledWith(saved.root, false);
  expect(workspace.restoreCheckpoint()).toBe(false);
});

test("opening selects the workspace's own target and writes nothing", async () => {
  const device = setup({ selectEmulator: async (set) => set({ kind: 'emulator' }) });
  device.host.open.mockResolvedValue(bench());
  await device.workspace.open();
  expect(device.selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'USB' });
  device.setDeviceId('fixture');
  await Promise.resolve();
  expect(device.host.setTarget).not.toHaveBeenCalled();
  expect(device.host.setLastSeen).not.toHaveBeenCalled();

  const emulator = setup({ selectEmulator: async (set) => set({ kind: 'emulator' }) });
  emulator.setTarget({ kind: 'midi', port: 'USB' });
  emulator.setDeviceId('fixture');
  await emulator.workspace.open();
  await Promise.resolve();
  expect(emulator.selectTarget).not.toHaveBeenCalled();
  expect(emulator.host.setTarget).not.toHaveBeenCalled();
  expect(emulator.host.setLastSeen).not.toHaveBeenCalled();
});

test('a failed Set Up Emulator start shows the start-failure notice and leaves the document as it is', async () => {
  const { workspace, host, firmware, saved } = setup();
  host.open.mockResolvedValue(bench(saved.root));
  await workspace.open();
  host.addEmulator.mockResolvedValue(saved);
  firmware.bootWorkspace.mockResolvedValue(false);
  await workspace.setUpEmulator();
  expect(workspace.error()).toEqual({ message: 'Start failed. See the Log.', action: 'show-log' });
  expect(host.setTarget).not.toHaveBeenCalled();
  expect(workspace.card()).toBeUndefined();
});
