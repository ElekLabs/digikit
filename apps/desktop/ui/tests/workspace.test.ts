import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { SavedWorkspace, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createRoot } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import { createWorkspace } from '../src/workspace';
import { createWorkspaces } from '../src/workspaces';
import type { WorkspaceBoot } from '../src/emulator/firmware';

function document(root = '/workspaces/demo', name = 'Demo'): SavedWorkspace {
  return {
    root,
    document: {
      schema: 'dk.workspace/2',
      name,
      id: 'fixture',
      firmware: {
        path: '/firmware.syx',
        sha256: 'a'.repeat(64),
        device: 'fixture',
        runtime: true,
        dsp: true,
        imageSha256: null,
      },
      target: { kind: 'emulator' },
      checkpoint: null,
      attachments: [{ name: 'old.profile.json', kind: 'capture', path: 'attachments/legacy.capture.json' }],
    },
  };
}

function setup(options: { loaded?: boolean; confirm?: boolean } = {}) {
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
    changed: vi.fn<WorkspaceHost['changed']>().mockResolvedValue(false),
    track: vi.fn<WorkspaceHost['track']>().mockResolvedValue(undefined),
    setRuntime: vi.fn<WorkspaceHost['setRuntime']>().mockResolvedValue(saved),
    attach: vi.fn<WorkspaceHost['attach']>().mockResolvedValue(saved),
    readCapture: vi.fn<WorkspaceHost['readCapture']>().mockResolvedValue('{}'),
    openAttachment: vi.fn<WorkspaceHost['openAttachment']>().mockResolvedValue(undefined),
  };
  const firmware = {
    source: () => ({ path: '/firmware.syx' }),
    emulatorLoaded: () => options.loaded ?? true,
    defaultRuntime: () => true,
    defaultDsp: () => true,
    bootWorkspace: vi.fn<(pin: WorkspaceBoot) => Promise<boolean>>().mockResolvedValue(true),
    setWorkspaceRuntime: vi.fn().mockResolvedValue(undefined),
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
  const workspace = createRoot((dispose) => {
    onTestFinished(dispose);
    return createWorkspace({
      host,
      firmware,
      workspaces,
      selectTarget,
      openCapture,
      confirm,
      pickFirmware: vi.fn().mockResolvedValue('/firmware.syx'),
      blocked: () => false,
      selectEmulator: async () => {},
      clearCapture: () => {},
    });
  });
  return { saved, workspace, host, firmware, openCapture, confirm, storage, workspaces, selectTarget };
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
  expect(host.save).toHaveBeenLastCalledWith(saved.root, '/private/card.img', saved.document.name);
});

test('a failed save keeps the active workspace, then Save As redirects future saves to the fork', async () => {
  const { workspace, host, saved } = setup();
  await workspace.open();
  await workspace.start();
  host.save.mockRejectedValueOnce(new Error('disk full'));
  await workspace.save();
  expect(workspace.saved()).toEqual(saved);
  expect(workspace.error()).toBe('disk full');
  const copy = document('/workspaces/copy', 'Demo Copy');
  host.create.mockResolvedValueOnce(copy);
  await workspace.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ fork: saved.root, card: '/private/card.img' }));
  await workspace.save();
  expect(host.save).toHaveBeenLastCalledWith(copy.root, '/private/card.img', copy.document.name);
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
  return { ...doc, document: { ...doc.document, checkpoint } };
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

test('a new firmware asks first only when the slot card changed since its checkpoint', async () => {
  const { workspace, host, confirm, firmware } = setup({ confirm: false });
  const created = slot('c'.repeat(64));
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/one.syx' });
  expect(confirm).not.toHaveBeenCalled();
  host.changed.mockResolvedValue(false);
  expect(await workspace.newFromFirmware({ path: '/two.syx' })).toBe(true);
  expect(confirm).not.toHaveBeenCalled();
  host.changed.mockResolvedValue(true);
  host.createUnsaved.mockClear();
  expect(await workspace.newFromFirmware({ path: '/three.syx' })).toBe(false);
  expect(confirm).toHaveBeenCalledOnce();
  expect(host.createUnsaved).not.toHaveBeenCalled();
  expect(firmware.closeWorkspace).toHaveBeenCalledTimes(1);
});

test('leaving the unsaved slot for another workspace checkpoints its card, and the slot is not a recent', async () => {
  const { workspace, host, workspaces } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await workspace.newFromFirmware({ path: '/fw.syx' });
  expect(workspaces.recent()).toEqual([]);
  await workspace.open('/workspaces/demo');
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', 'Untitled Workspace');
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
    target: { kind: 'device', device: registry.runtimeIds[0]!, port: 'Digitone II' },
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
