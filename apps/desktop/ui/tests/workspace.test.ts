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
import type { HardwareFacts, LeaveChoice } from '../src/workspace-decisions';
import type { WorkspaceLayout } from '../src/workspace-layout';
import type { SlowChoice } from '../src/workspace-leave';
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
    layout?: WorkspaceLayout;
    selectEmulator?: (setTarget: (t: Target) => void) => Promise<void>;
    choice?: LeaveChoice;
  } = {},
) {
  const saved = document();
  const host = {
    pick: vi.fn<WorkspaceHost['pick']>().mockResolvedValue('/chosen'),
    open: vi.fn<WorkspaceHost['open']>().mockResolvedValue(saved),
    create: vi.fn<WorkspaceHost['create']>().mockResolvedValue(saved),
    mount: vi.fn<WorkspaceHost['mount']>().mockResolvedValue([saved, '/private/card.img']),
    release: vi.fn<WorkspaceHost['release']>().mockResolvedValue(undefined),
    // the host writes the document it is given (the card's fields aside)
    save: vi.fn<WorkspaceHost['save']>().mockImplementation(async (root, _card, doc) => ({ root, document: doc })),
    copyDspReport: vi.fn<WorkspaceHost['copyDspReport']>().mockResolvedValue(`dsp/${'a'.repeat(64)}`),
    preserve: vi.fn<WorkspaceHost['preserve']>().mockResolvedValue(undefined),
    slotRoot: vi.fn<WorkspaceHost['slotRoot']>().mockResolvedValue('/state/unsaved'),
    createUnsaved: vi
      .fn<WorkspaceHost['createUnsaved']>()
      .mockResolvedValue(document('/state/unsaved', 'Untitled Workspace')),
    digest: vi.fn<WorkspaceHost['digest']>().mockResolvedValue('d1'),
    track: vi.fn<WorkspaceHost['track']>().mockResolvedValue(undefined),
    createHardware: vi.fn<WorkspaceHost['createHardware']>().mockResolvedValue(saved),
    createUnsavedHardware: vi.fn<WorkspaceHost['createUnsavedHardware']>().mockResolvedValue(saved),
    addEmulator: vi.fn<WorkspaceHost['addEmulator']>().mockResolvedValue(emulatorOf(saved.document)),
    refollow: vi.fn<WorkspaceHost['refollow']>().mockResolvedValue({ sha256: 'f'.repeat(64), device: 'fixture' }),
    attach: vi
      .fn<WorkspaceHost['attach']>()
      .mockResolvedValue({ name: 'take.wav', kind: 'audio', path: 'attachments/take.wav' }),
    saveRecovery: vi.fn<WorkspaceHost['saveRecovery']>().mockImplementation(async (_root, _card, doc) => doc),
    restoreRecovery: vi.fn<WorkspaceHost['restoreRecovery']>().mockResolvedValue(saved.document),
    discardRecovery: vi.fn<WorkspaceHost['discardRecovery']>().mockResolvedValue(undefined),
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
    lastFailure: vi.fn<() => string | undefined>().mockReturnValue(undefined),
  };
  const storage = memoryKeyValue();
  const openCapture = vi.fn(async (file: Pick<File, 'name' | 'text'>) => {
    await file.text();
  });
  const confirm = vi.fn().mockResolvedValue(options.confirm ?? true);
  // Don't Save when the test lets changes go, Cancel when it does not (a test of Save sets `choice`)
  const decide = vi
    .fn<(prompt: { message: string; save: string; discard: string }) => Promise<LeaveChoice>>()
    .mockResolvedValue(options.choice ?? ((options.confirm ?? true) ? 'discard' : 'cancel'));
  const slow = vi
    .fn<(prompt: { message: string; leave: string; wait: string }) => Promise<SlowChoice>>()
    .mockResolvedValue('leave');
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
      decide,
      slow,
      pickFirmware: vi.fn().mockResolvedValue('/firmware.syx'),
      blocked: options.blocked ?? (() => false),
      layout: options.layout,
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
    decide,
    slow,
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
  expect(host.save).toHaveBeenLastCalledWith(saved.root, '/private/card.img', saved.document, { resume: true });
});

test('a failed save keeps the active workspace, then Save As redirects future saves to the fork', async () => {
  const { workspace, host, saved, log } = setup();
  await workspace.open();
  await workspace.start();
  host.save.mockRejectedValueOnce(new Error('disk full'));
  await workspace.save();
  expect(workspace.saved()).toEqual(saved);
  expect(log.filter((line) => line.level === 'error')).toEqual([expect.objectContaining({ detail: 'disk full' })]);
  workspace.setName('Renamed');
  host.save.mockRejectedValueOnce(new Error('disk full'));
  await workspace.save();
  expect(workspace.edited(), 'a failed save leaves the document changed').toBe(true);
  expect(workspace.error()).toEqual({ message: 'Workspace not saved. disk full.', action: 'show-log' });
  const copy = document('/workspaces/copy', 'Demo Copy');
  host.create.mockResolvedValueOnce(copy);
  await workspace.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ fork: saved.root, card: '/private/card.img' }));
  await workspace.save();
  expect(host.save).toHaveBeenLastCalledWith(copy.root, '/private/card.img', copy.document, { resume: true });
});

test('closing or reverting a working card respects the discard choice', async () => {
  const { workspace, firmware, confirm, decide } = setup({ confirm: false });
  await workspace.open();
  await workspace.start();
  await workspace.close();
  await workspace.revert();
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(decide).toHaveBeenCalledOnce();
  expect(confirm).toHaveBeenCalledOnce();
  expect(workspace.card()).toBe('/private/card.img');
});

test('a DSP selection is an edit: the report is copied at once, the selection reaches the folder with Save, and the working card is left alone', async () => {
  const { workspace, host, saved, firmware } = setup();
  await workspace.open();
  await workspace.start();
  workspace.setName('Draft name');
  const dsp = { module: 'some/fx', reportFolder: `dsp/${'a'.repeat(64)}` };
  const update = { ...saved, document: { ...saved.document, dsp } };
  const source = { folder: '/picked/report', sha256: 'b'.repeat(64) };
  await workspace.saveDsp(dsp.module, source);
  expect(host.copyDspReport).toHaveBeenCalledWith(saved.root, dsp.module, source);
  expect(host.save).not.toHaveBeenCalled();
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
  expect(host.save).toHaveBeenLastCalledWith(
    saved.root,
    '/private/card.img',
    expect.objectContaining({ dsp, name: 'Draft name' }),
    { resume: true },
  );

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

test('a firmware makes a new unsaved workspace: a fresh card is mounted as fresh and the host tracks its document for quit', async () => {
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
  expect(host.track).toHaveBeenLastCalledWith(
    expect.objectContaining({ name: 'Untitled Workspace' }),
    '/state/unsaved',
  );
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
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', created.document);
  expect(workspace.saved()).toBe(checkpointed);
  expect(host.track).toHaveBeenLastCalledWith(checkpointed.document, '/state/unsaved');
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
  expect(await follow!()).toEqual({ sourceSha256: 'f'.repeat(64) });
  expect(host.refollow).toHaveBeenCalledWith('/state/unsaved');
  expect(emulatorOf(workspace.saved()!.document).firmware).toMatchObject({ sha256: 'f'.repeat(64), imageSha256: null });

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
  expect(host.track).toHaveBeenLastCalledWith(expect.objectContaining({ name: 'Copy' }), '/workspaces/copy');
});

const STALE_IMAGE = 'loading fw.syx failed: the patched image differs from the saved session';

function refuseOnce(firmware: ReturnType<typeof setup>['firmware']) {
  firmware.bootWorkspace.mockImplementationOnce(async () => false);
  firmware.lastFailure.mockReturnValueOnce(STALE_IMAGE);
}

test('the unsaved workspace with a stale image pin starts on the current build and drops the pin', async () => {
  const { workspace, host, firmware } = setup();
  const created = slot();
  const pinned = {
    ...created,
    document: {
      ...created.document,
      emulator: {
        ...emulatorOf(created.document),
        firmware: { ...emulatorOf(created.document).firmware, imageSha256: 'b'.repeat(64) },
      },
    },
  };
  host.createUnsaved.mockResolvedValue(pinned);
  host.mount.mockResolvedValue([pinned, '/private/card.img']);
  refuseOnce(firmware);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(firmware.bootWorkspace.mock.calls.map(([pin]) => pin.imageSha256)).toEqual(['b'.repeat(64), undefined]);
  expect(emulatorOf(workspace.saved()!.document).firmware.imageSha256).toBeNull();
  expect(workspace.error()).toBeUndefined();
});

test('a saved workspace with a stale image pin is refused with one action, and Use Current Firmware starts it', async () => {
  const { workspace, host, firmware, saved } = setup();
  const pinned = {
    ...saved,
    document: {
      ...saved.document,
      emulator: {
        ...emulatorOf(saved.document),
        firmware: { ...emulatorOf(saved.document).firmware, imageSha256: 'b'.repeat(64) },
      },
    },
  };
  host.open.mockResolvedValue(pinned);
  host.mount.mockResolvedValue([pinned, '/private/card.img']);
  await workspace.open('/workspaces/demo');
  refuseOnce(firmware);
  await workspace.start().catch(() => {});
  expect(firmware.bootWorkspace).toHaveBeenCalledTimes(1);
  expect(workspace.error()).toEqual({
    message: 'Firmware changed since this workspace was saved.',
    action: 'use-current-firmware',
  });
  await workspace.useCurrentFirmware();
  expect(firmware.bootWorkspace.mock.calls[1]![0].imageSha256).toBeUndefined();
  expect(emulatorOf(workspace.saved()!.document).firmware.imageSha256).toBeNull();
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
  expect(host.save).toHaveBeenCalledExactlyOnceWith('/state/unsaved', '/private/card.img', created.document);
});

test('a saved workspace is not autosaved: its changed card is copied to the recovery copy, once, and the folder is not written', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, saved } = setup();
  await workspace.open();
  await workspace.start();
  host.digest.mockResolvedValue('d2');
  await vi.advanceTimersByTimeAsync(120_000);
  expect(host.saveRecovery).toHaveBeenCalledExactlyOnceWith(saved.root, '/private/card.img', saved.document);
  await vi.advanceTimersByTimeAsync(480_000);
  expect(host.saveRecovery).toHaveBeenCalledOnce(); // the card is as it was at the copy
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
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', created.document, {
    resume: true,
  });
  expect(workspaces.recent().map((r) => r.root)).toEqual(['/workspaces/demo']);
});

test('the Runtime tick on an open workspace edits the document and restarts the workspace', async () => {
  const { workspace, host, firmware } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.setRuntime(false);
  expect(emulatorOf(workspace.saved()!.document).firmware).toMatchObject({ runtime: false, imageSha256: null });
  expect(host.save).not.toHaveBeenCalled();
  expect(workspace.edited()).toBe(true);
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

test('the DSP tick on an open workspace edits the document and restarts the workspace', async () => {
  const { workspace, host, firmware } = setup();
  await workspace.open();
  await workspace.start();
  await workspace.setDsp(false);
  expect(emulatorOf(workspace.saved()!.document).firmware).toMatchObject({ dsp: false, imageSha256: null });
  expect(host.save).not.toHaveBeenCalled();
  expect(firmware.setWorkspaceDsp).toHaveBeenCalledWith(false);
});

test('the target the user selects with a workspace open is an edit of it; the workspace moving the target itself is not', async () => {
  const { workspace, host, setTarget, setDeviceId } = setup({
    selectEmulator: async (set) => set({ kind: 'emulator' }),
  });
  setTarget({ kind: 'midi', port: 'USB' });
  await Promise.resolve();
  expect(workspace.saved()).toBeUndefined(); // no workspace open: nothing to edit
  await workspace.open();
  setTarget({ kind: 'emulator' });
  setTarget({ kind: 'midi', port: 'Port' });
  expect(workspace.saved()?.document.target).toBe('emulator'); // the device id is not known yet: the previous target stays
  expect(workspace.edited()).toBe(false);
  setDeviceId('fixture');
  expect(workspace.saved()?.document).toMatchObject({ target: 'hardware', hardware: { port: 'Port' } });
  expect(workspace.edited()).toBe(true);
  expect(host.save).not.toHaveBeenCalled(); // nothing reaches the disk on an edit
  await workspace.start(); // selects the emulator itself
  expect(workspace.saved()?.document.target).toBe('hardware');
});

test('a switch of target, then Save, writes once with the latest document', async () => {
  const { workspace, host, setTarget, setDeviceId, saved } = setup();
  await workspace.open();
  setTarget({ kind: 'midi', port: 'One' });
  setDeviceId('fixture');
  setTarget({ kind: 'midi', port: 'Two' });
  expect(host.save).not.toHaveBeenCalled();
  await workspace.save();
  expect(host.save).toHaveBeenCalledExactlyOnceWith(
    saved.root,
    undefined,
    expect.objectContaining({ target: 'hardware', hardware: { port: 'Two' } }),
  );
  expect(workspace.edited()).toBe(false);
});

test("quitting asks when only the target changed, and not for a device seen alone; Cancel stays, Save writes, Don't Save deletes the working folder", async () => {
  const { workspace, setTarget, setDeviceId, decide, host } = setup({ choice: 'cancel' });
  await workspace.open();
  expect(await workspace.quit()).toBe(true);
  expect(decide).not.toHaveBeenCalled();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  expect(await workspace.quit(), 'Cancel').toBe(false);
  expect(decide).toHaveBeenCalledWith(expect.objectContaining({ save: 'Save', discard: "Don't Save" }));
  expect(host.save).not.toHaveBeenCalled();
  expect(host.discardRecovery).not.toHaveBeenCalled();
  decide.mockResolvedValueOnce('save');
  expect(await workspace.quit(), 'Save').toBe(true);
  expect(host.save).toHaveBeenCalledOnce();
  expect(workspace.edited()).toBe(false);
});

test("quitting with Don't Save deletes the working folder, and a Save that fails stays open", async () => {
  const { workspace, host, decide, saved } = setup();
  await workspace.open();
  workspace.setName('Changed');
  decide.mockResolvedValueOnce('save');
  host.save.mockRejectedValueOnce(new Error('disk full'));
  expect(await workspace.quit(), 'a failed Save does not quit').toBe(false);
  expect(workspace.edited()).toBe(true);
  decide.mockResolvedValueOnce('discard');
  expect(await workspace.quit()).toBe(true);
  expect(host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
});

test('the unsaved workspace quits without a question, after one persist to the slot with its running state', async () => {
  const { workspace, host, decide } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  host.save.mockResolvedValue(created);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.save.mockClear();
  expect(await workspace.quit()).toBe(true);
  expect(decide).not.toHaveBeenCalled();
  expect(host.save).toHaveBeenCalledExactlyOnceWith('/state/unsaved', '/private/card.img', created.document, {
    resume: true,
  });
});

test('an edit made while Save runs stays, the workspace stays changed, and the autosave writes it to the working folder', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, saved } = setup();
  await workspace.open();
  workspace.setName('One');
  let finish!: () => void;
  host.save.mockImplementationOnce(
    (root, _card, doc) => new Promise((resolve) => (finish = () => resolve({ root, document: doc }))),
  );
  const saving = workspace.save();
  await vi.advanceTimersByTimeAsync(0);
  workspace.setName('Two');
  finish();
  await saving;
  expect(host.save).toHaveBeenCalledOnce();
  expect(workspace.name()).toBe('Two');
  expect(workspace.edited()).toBe(true);
  expect(host.discardRecovery, 'the copy stays: it holds the edit').not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(4000);
  expect(host.saveRecovery).toHaveBeenCalledExactlyOnceWith(
    saved.root,
    undefined,
    expect.objectContaining({ name: 'Two' }),
  );
});

test('Save As gives the copy a new id, keeps the edits not saved yet, and the copy is the open workspace', async () => {
  const { workspace, host, saved } = setup();
  await workspace.open();
  workspace.setName('Edited');
  const copy = document('/workspaces/copy', 'Edited Copy');
  host.create.mockResolvedValueOnce(copy);
  await workspace.saveAs();
  const given = host.create.mock.calls[0]![0];
  expect(given.fork).toBe(saved.root);
  expect(given.document?.id).not.toBe(saved.document.id);
  expect(given.document?.name).toBe('Edited Copy');
  expect(workspace.saved()).toBe(copy);
  expect(host.discardRecovery).toHaveBeenCalledWith(saved.document.id);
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
  // the host's answer names the checkpoint of the card it read
  host.save.mockImplementation(async (root, _card, doc) => ({
    root,
    document: { ...doc, emulator: { ...emulatorOf(doc), card: { ...emulatorOf(doc).card, checkpoint: 'd2' } } },
  }));
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.save.mockClear();
  host.digest.mockResolvedValue('d2');
  await vi.advanceTimersByTimeAsync(120_000);
  expect(host.save, 'the autosave is the overlay alone').toHaveBeenCalledExactlyOnceWith(
    '/state/unsaved',
    '/private/card.img',
    created.document,
  );
  host.save.mockClear();
  await workspace.save();
  expect(host.save).toHaveBeenCalledExactlyOnceWith(
    '/state/unsaved',
    '/private/card.img',
    expect.objectContaining({ id: created.document.id }),
    {
      resume: true,
    },
  );
  host.save.mockClear();
  await workspace.close();
  expect(host.save).toHaveBeenCalledExactlyOnceWith(
    '/state/unsaved',
    '/private/card.img',
    expect.objectContaining({ id: created.document.id }),
    {
      resume: true,
    },
  );
  await workspace.newFromFirmware({ path: '/fw.syx' });
  host.save.mockClear();
  await workspace.newWorkspace();
  expect(host.save).toHaveBeenCalledExactlyOnceWith(
    '/state/unsaved',
    '/private/card.img',
    expect.objectContaining({ id: created.document.id }),
    {
      resume: true,
    },
  );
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

test('dropping the resume record of the open workspace is an edit that does not mark it changed', async () => {
  const { workspace, host, firmware } = setup();
  host.open.mockResolvedValue(resumed());
  host.mount.mockResolvedValue([resumed(), '/private/card.img']);
  await workspace.open('/workspaces/demo');
  await workspace.start();
  await firmware.bootWorkspace.mock.calls[0]![0].dropResume!();
  expect(workspace.saved()?.document.emulator?.resume).toBeUndefined();
  expect(workspace.edited()).toBe(false); // a fact about the card, written with the next save
  expect(host.save).not.toHaveBeenCalled();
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
    'Card mounted. Save to write a checkpoint.',
  ]);
  expect(log.filter((line) => line.text.endsWith(' s'))).toHaveLength(5);
  expect(firmware.bootWorkspace).toHaveBeenCalledOnce();
  expect(jobs.currentJob()).toBeUndefined();
});

test('a firmware picked during a boot stops that boot and boots the new file once', async () => {
  const { workspace, host, firmware, jobs } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  const cancelled = vi.fn();
  // the first boot is an emulator job that ends false when it is cancelled, like the controller's
  firmware.bootWorkspace.mockImplementationOnce(async (pin) => {
    let stop!: () => void;
    const stopped = new Promise<void>((resolve) => (stop = resolve));
    await jobs.runJob(`Loading ${pin.path}`, { group: 'emulator', cancel: () => (cancelled(), stop()) }, () => stopped);
    return false;
  });
  const first = workspace.newFromFirmware({ path: '/one.syx' });
  await vi.waitFor(() => expect(jobs.busy('emulator')).toBe(true));
  expect(await workspace.newFromFirmware({ path: '/two.syx' })).toBe(true);
  await first;
  expect(cancelled).toHaveBeenCalledOnce();
  expect(firmware.bootWorkspace).toHaveBeenCalledTimes(2);
  expect(host.createUnsaved.mock.calls.map((c) => c[0].firmware)).toEqual(['/one.syx', '/two.syx']);
  expect(jobs.busy('library')).toBe(false);
  expect(jobs.busy('emulator')).toBe(false);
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

test('a switch to hardware and back leaves the emulator and its card running and records each target', async () => {
  const { workspace, host, firmware, setTarget, setDeviceId } = setup();
  await workspace.open();
  await workspace.start();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  expect(workspace.saved()?.document.target).toBe('hardware');
  expect(host.save).not.toHaveBeenCalled();
  expect(firmware.closeWorkspace).not.toHaveBeenCalled();
  expect(workspace.card()).toBe('/private/card.img');
  expect(workspace.hasEmulator()).toBe(true);
  setTarget({ kind: 'emulator' });
  setDeviceId(undefined);
  expect(workspace.saved()?.document.target).toBe('emulator');
  expect(workspace.saved()?.document.hardware?.port).toBe('USB');
  expect(workspace.card()).toBe('/private/card.img');
});

test('Save on hardware writes the document, and the mounted card with its running state; a hardware workspace saves no card', async () => {
  const { workspace, host, setTarget, setDeviceId, saved, log } = setup();
  await workspace.open();
  await workspace.start();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  expect(workspace.saved()?.document.target).toBe('hardware');
  await workspace.save();
  expect(host.save).toHaveBeenLastCalledWith(
    saved.root,
    '/private/card.img',
    expect.objectContaining({ target: 'hardware' }),
    { resume: true },
  );
  expect(log.filter((line) => line.level === 'error')).toEqual([]);

  const only = setup();
  only.host.open.mockResolvedValue(bench());
  only.host.save.mockResolvedValue(bench());
  await only.workspace.open();
  expect(only.workspace.card()).toBeUndefined();
  await only.workspace.save();
  expect(only.host.save).toHaveBeenLastCalledWith('/workspaces/bench', undefined, bench().document);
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

test('Set Up Emulator builds the card into the open workspace, starts it and switches to the emulator; Save then writes the section', async () => {
  const { workspace, host, firmware, saved } = setup();
  host.open.mockResolvedValue(bench(saved.root));
  await workspace.open();
  expect(workspace.hasEmulator()).toBe(false);
  const section = emulatorOf(saved.document);
  host.addEmulator.mockResolvedValue(section);
  await workspace.setUpEmulator();
  expect(host.addEmulator).toHaveBeenCalledWith(saved.root, '/firmware.syx', true, true);
  expect(host.mount).toHaveBeenCalledWith(saved.root, expect.objectContaining({ emulator: section }), undefined);
  expect(firmware.bootWorkspace).toHaveBeenCalledOnce();
  expect(workspace.saved()?.document).toMatchObject({ target: 'emulator', emulator: section });
  expect(workspace.hasEmulator()).toBe(true);
  expect(workspace.card()).toBe('/private/card.img');
  expect(host.save).not.toHaveBeenCalled(); // the card is in the folder; the document waits for Save
  expect(workspace.edited()).toBe(true);
  await workspace.save();
  expect(host.save).toHaveBeenCalledExactlyOnceWith(
    saved.root,
    '/private/card.img',
    expect.objectContaining({ target: 'emulator', emulator: section }),
    { resume: true },
  );
  expect(workspace.edited()).toBe(false);
  // a workspace that has the emulator does not set it up again
  host.addEmulator.mockClear();
  await workspace.setUpEmulator();
  expect(host.addEmulator).not.toHaveBeenCalled();
});

test('a connected device of the workspace model is recorded, without marking the workspace changed; another model is not, and the Target menu warns', async () => {
  const { workspace, host, setTarget, setDeviceId, hardware } = setup();
  host.open.mockResolvedValue(bench());
  await workspace.open();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  await vi.waitFor(() => expect(workspace.hardwareDetail()).toBe('OS 1.12 · Runtime 0.5.2'));
  expect(workspace.saved()?.document.hardware?.lastSeen).toMatchObject({
    os: '1.12',
    runtime: '0.5.2',
    imageId: 'ab12',
  });
  expect(workspace.edited()).toBe(false); // a fact, not an edit: it is written with the next save
  expect(host.save).not.toHaveBeenCalled();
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
  expect(other.workspace.saved()?.document.hardware?.lastSeen).toBeUndefined();
  expect(hardware.read).toHaveBeenCalledOnce();
});

test('an attachment carries the target it came from, and a capture context names the target and has no checkpoint on hardware', async () => {
  const { workspace, host, setTarget, saved } = setup();
  await workspace.open();
  await workspace.attach();
  expect(host.attach).toHaveBeenLastCalledWith(saved.root, '/chosen', 'emulator');
  expect(workspace.saved()?.document.attachments.map((a) => a.path)).toEqual([
    'attachments/legacy.capture.json',
    'attachments/take.wav',
  ]);
  expect(workspace.edited()).toBe(true);
  setTarget({ kind: 'midi', port: 'USB' });
  await workspace.attach();
  expect(host.attach).toHaveBeenLastCalledWith(saved.root, '/chosen', 'hardware');
  expect(workspace.saved()?.document.attachments, 'the same file is listed once').toHaveLength(2);
  expect(workspace.captureContext('hardware')).toEqual({
    id: 'fixture',
    saved_checkpoint: null,
    working_card: false,
    target: 'hardware',
  });
  expect(workspace.captureContext('emulator')).toBeUndefined(); // no card mounted
});

test("the restore choice is the open workspace's, and a new workspace takes the app default", async () => {
  const { workspace, host } = setup();
  await workspace.open();
  expect(workspace.restoreCheckpoint()).toBe(true);
  await workspace.setRestoreCheckpoint(false);
  expect(workspace.restoreCheckpoint()).toBe(false);
  expect(host.save).not.toHaveBeenCalled();
});

test("opening selects the workspace's own target and writes nothing", async () => {
  const device = setup({ selectEmulator: async (set) => set({ kind: 'emulator' }) });
  device.host.open.mockResolvedValue(bench());
  await device.workspace.open();
  expect(device.selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'USB' });
  device.setDeviceId('fixture');
  await Promise.resolve();
  expect(device.workspace.edited()).toBe(false);
  expect(device.host.save).not.toHaveBeenCalled();

  const emulator = setup({ selectEmulator: async (set) => set({ kind: 'emulator' }) });
  emulator.setTarget({ kind: 'midi', port: 'USB' });
  emulator.setDeviceId('fixture');
  await emulator.workspace.open();
  await Promise.resolve();
  expect(emulator.selectTarget).not.toHaveBeenCalled();
  expect(emulator.workspace.edited()).toBe(false);
  expect(emulator.host.save).not.toHaveBeenCalled();
});

test('a failed Set Up Emulator start shows the start-failure notice and leaves the document as it is', async () => {
  const { workspace, host, firmware, saved } = setup();
  host.open.mockResolvedValue(bench(saved.root));
  await workspace.open();
  host.addEmulator.mockResolvedValue(emulatorOf(saved.document));
  firmware.bootWorkspace.mockResolvedValue(false);
  await workspace.setUpEmulator();
  expect(workspace.error()).toEqual({ message: 'Start failed. See the Log.', action: 'show-log' });
  expect(workspace.saved()?.document.target).toBe('hardware'); // the switch comes after a good start
  expect(workspace.card()).toBeUndefined();
});

/** What the open reports when the working folder holds a document that differs from the saved one. */
const found = (overrides: { recoveredMs?: number; savedMs?: number } = {}) => ({
  recoveredMs: overrides.recoveredMs ?? 2000,
  savedMs: overrides.savedMs ?? 1000,
});

test('work in the working folder that is newer than the saved workspace is offered on open and read only when restored; Restore makes it the current document, still to be saved', async () => {
  const { workspace, host, saved } = setup();
  const working = { ...saved.document, name: 'Edited before the crash' };
  host.open.mockResolvedValue({ ...saved, recovery: found() });
  host.restoreRecovery.mockResolvedValue(working);
  await workspace.open();
  expect(host.restoreRecovery, 'the working document is not read for an offer').not.toHaveBeenCalled();
  expect(workspace.recovered()).toEqual(found());
  expect(workspace.edited()).toBe(false);
  await workspace.restoreRecovery();
  expect(host.restoreRecovery).toHaveBeenCalledExactlyOnceWith(saved.root, saved.document.id);
  expect(workspace.name()).toBe('Edited before the crash');
  expect(workspace.edited()).toBe(true);
  expect(workspace.recovered()).toBeUndefined();
  expect(host.save).not.toHaveBeenCalled();
});

test('Discard of the offer deletes the working folder; work older than the saved workspace is deleted unasked', async () => {
  const { workspace, host, saved } = setup();
  host.open.mockResolvedValue({ ...saved, recovery: found() });
  await workspace.open();
  await workspace.discardRecovery();
  expect(host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
  expect(workspace.recovered()).toBeUndefined();

  const next = setup();
  next.host.open.mockResolvedValue({ ...saved, recovery: found({ recoveredMs: 500 }) });
  await next.workspace.open();
  expect(next.workspace.recovered()).toBeUndefined();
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
  expect(host.saveRecovery).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1000);
  expect(host.saveRecovery).toHaveBeenCalledExactlyOnceWith(
    saved.root,
    undefined,
    expect.objectContaining({ name: 'Two' }),
  );
  expect(host.save, 'the folder is written only by Save').not.toHaveBeenCalled();

  await workspace.save();
  expect(host.save).toHaveBeenCalledOnce();
  expect(host.discardRecovery).toHaveBeenCalledWith(saved.document.id);

  host.discardRecovery.mockClear();
  workspace.setName('Three');
  await workspace.close();
  expect(host.discardRecovery).toHaveBeenCalledWith(saved.document.id);
  await vi.advanceTimersByTimeAsync(10_000);
  expect(host.saveRecovery).toHaveBeenCalledOnce(); // nothing is written for a closed workspace
});

test('the unsaved slot keeps no recovery copy: it is its own', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host } = setup();
  host.createUnsaved.mockResolvedValue(slot());
  host.mount.mockResolvedValue([slot(), '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  workspace.setName('Slot edit');
  await vi.advanceTimersByTimeAsync(10_000);
  expect(host.saveRecovery).not.toHaveBeenCalled();
  expect(host.save, 'the slot is written in place').toHaveBeenCalledExactlyOnceWith(
    '/state/unsaved',
    '/private/card.img',
    expect.objectContaining({ name: 'Slot edit' }),
  );
});

test("closing with changes asks; Save writes then closes, Cancel stays, and Don't Save deletes the working folder and closes", async () => {
  const { workspace, host, decide, saved } = setup({ choice: 'cancel' });
  await workspace.open();
  workspace.setName('Changed');
  await workspace.close();
  expect(decide).toHaveBeenCalledOnce();
  expect(workspace.saved(), 'Cancel stays').toBeDefined();
  decide.mockResolvedValueOnce('save');
  host.save.mockRejectedValueOnce(new Error('disk full'));
  await workspace.close();
  expect(workspace.saved(), 'a failed Save stays').toBeDefined();
  expect(host.discardRecovery).not.toHaveBeenCalled();
  decide.mockResolvedValueOnce('discard');
  await workspace.close();
  expect(host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
  expect(host.save).toHaveBeenCalledOnce();
  expect(workspace.saved()).toBeUndefined();
});

test("Don't Save deletes the working folder only after the autosave write that runs has ended, and nothing writes it back", async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, decide, saved } = setup();
  await workspace.open();
  workspace.setName('Changed');
  const order: string[] = [];
  let finish!: () => void;
  host.saveRecovery.mockImplementationOnce(
    (_root, _card, doc) =>
      new Promise((resolve) => {
        order.push('write starts');
        finish = () => {
          order.push('write ends');
          resolve(doc);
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
  expect(await quitting).toBe(true);
  expect(order).toEqual(['write starts', 'write ends', 'discard']);
  workspace.setName('Late edit');
  await vi.advanceTimersByTimeAsync(130_000);
  expect(host.saveRecovery, 'the autosave is off once the changes are being dropped').toHaveBeenCalledOnce();
  expect(host.discardRecovery).toHaveBeenCalledExactlyOnceWith(saved.document.id);
});

test('a write that takes more than 30 s asks before quit goes on: Keep Waiting waits again, Quit Anyway goes on, Cancel stays', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, decide, slow } = setup();
  await workspace.open();
  workspace.setName('Changed');
  host.saveRecovery.mockImplementationOnce(() => new Promise(() => {}));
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
  expect(await quitting, 'Cancel stays').toBe(false);
  expect(host.discardRecovery).not.toHaveBeenCalled();
  slow.mockResolvedValueOnce('leave');
  const again = workspace.quit();
  await vi.advanceTimersByTimeAsync(30_000);
  expect(await again, 'Quit Anyway').toBe(true);
});

test('a Close with a write that takes too long names Close Anyway', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { workspace, host, slow } = setup();
  await workspace.open();
  workspace.setName('Changed');
  host.saveRecovery.mockImplementationOnce(() => new Promise(() => {}));
  await vi.advanceTimersByTimeAsync(4000);
  slow.mockResolvedValueOnce('cancel');
  const closing = workspace.close();
  await vi.advanceTimersByTimeAsync(30_000);
  await closing;
  expect(slow).toHaveBeenCalledWith(expect.objectContaining({ leave: 'Close Anyway' }));
  expect(workspace.saved(), 'Cancel keeps the workspace open').toBeDefined();
});

/** A layout owner that writes down the order of what the workspace asks of it and of the host. */
function orderedLayout(order: string[]): WorkspaceLayout {
  return {
    flush: async () => void order.push('layout flushed'),
    duringSaveAs: async (save) => {
      order.push('layout flushed');
      try {
        return await save();
      } finally {
        order.push('save as done');
      }
    },
  };
}

test('Save As flushes the layout before the copy is made, Close before the card and the document go, and a quit that may go before it goes', async () => {
  const order: string[] = [];
  const { workspace, host, firmware, saved } = setup({ layout: orderedLayout(order) });
  await workspace.open();
  await workspace.start();
  host.create.mockImplementationOnce(async () => {
    order.push('copy made');
    return document('/workspaces/copy', 'Demo Copy');
  });
  await workspace.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ fork: saved.root }));
  expect(order).toEqual(['layout flushed', 'copy made', 'save as done']);
  order.length = 0;
  firmware.closeWorkspace.mockImplementationOnce(async () => void order.push('card closed'));
  await workspace.close();
  expect(order).toEqual(['layout flushed', 'card closed']);
  order.length = 0;
  expect(await workspace.quit()).toBe(true);
  expect(order).toEqual(['layout flushed']);
});

test('a quit that is cancelled flushes nothing', async () => {
  const order: string[] = [];
  const { workspace, setTarget, setDeviceId } = setup({ choice: 'cancel', layout: orderedLayout(order) });
  await workspace.open();
  setTarget({ kind: 'midi', port: 'USB' });
  setDeviceId('fixture');
  expect(await workspace.quit()).toBe(false);
  expect(order).toEqual([]);
});
