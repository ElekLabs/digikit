import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { SavedSession, SessionHost } from '@digi/workbench-core/host/session.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createRoot } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import { createWorkspaceSession } from '../src/workspace-session';
import { createWorkspaceSessions } from '../src/workspace-sessions';
import type { SessionBoot } from '../src/emulator/firmware';

function document(root = '/sessions/demo', name = 'Demo'): SavedSession {
  return {
    root,
    document: {
      schema: 'dk.session/2',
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
    pick: vi.fn<SessionHost['pick']>().mockResolvedValue('/chosen'),
    open: vi.fn<SessionHost['open']>().mockResolvedValue(saved),
    create: vi.fn<SessionHost['create']>().mockResolvedValue(saved),
    mount: vi.fn<SessionHost['mount']>().mockResolvedValue([saved, '/private/card.img']),
    release: vi.fn<SessionHost['release']>().mockResolvedValue(undefined),
    save: vi.fn<SessionHost['save']>().mockResolvedValue(saved),
    saveDsp: vi.fn<SessionHost['saveDsp']>().mockResolvedValue(saved),
    preserve: vi.fn<SessionHost['preserve']>().mockResolvedValue(undefined),
    slotRoot: vi.fn<SessionHost['slotRoot']>().mockResolvedValue('/state/unsaved'),
    createUnsaved: vi
      .fn<SessionHost['createUnsaved']>()
      .mockResolvedValue(document('/state/unsaved', 'Untitled Session')),
    changed: vi.fn<SessionHost['changed']>().mockResolvedValue(false),
    track: vi.fn<SessionHost['track']>().mockResolvedValue(undefined),
    setRuntime: vi.fn<SessionHost['setRuntime']>().mockResolvedValue(saved),
    attach: vi.fn<SessionHost['attach']>().mockResolvedValue(saved),
    readCapture: vi.fn<SessionHost['readCapture']>().mockResolvedValue('{}'),
    openAttachment: vi.fn<SessionHost['openAttachment']>().mockResolvedValue(undefined),
  };
  const firmware = {
    source: () => ({ path: '/firmware.syx' }),
    emulatorLoaded: () => options.loaded ?? true,
    defaultRuntime: () => true,
    defaultDsp: () => true,
    bootSession: vi.fn<(pin: SessionBoot) => Promise<boolean>>().mockResolvedValue(true),
    setSessionRuntime: vi.fn().mockResolvedValue(undefined),
    updateSessionBuild: vi.fn(),
    closeSession: vi.fn().mockResolvedValue(undefined),
  };
  const storage = memoryKeyValue();
  const openCapture = vi.fn(async (file: Pick<File, 'name' | 'text'>) => {
    await file.text();
  });
  const confirm = vi.fn().mockResolvedValue(options.confirm ?? true);
  const sessions = createWorkspaceSessions({ storage, host });
  const selectTarget = vi.fn(async () => {});
  const session = createRoot((dispose) => {
    onTestFinished(dispose);
    return createWorkspaceSession({
      host,
      firmware,
      sessions,
      selectTarget,
      openCapture,
      confirm,
      pickFirmware: vi.fn().mockResolvedValue('/firmware.syx'),
      blocked: () => false,
      selectEmulator: async () => {},
      clearCapture: () => {},
    });
  });
  return { saved, session, host, firmware, openCapture, confirm, storage, sessions, selectTarget };
}

test('first Save As checkpoints the regular card into Untitled Session without replacing the mount', async () => {
  const { session, host, firmware } = setup();
  expect(session.name()).toBe('Untitled Session');
  await session.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ name: 'Untitled Session', source: 'live' }));
  expect(session.saved()).toBeDefined();
  expect(firmware.bootSession).not.toHaveBeenCalled();
  expect(session.card()).toBeUndefined();
});

test('a saved session and its legacy capture open while offline, then Start mounts the card', async () => {
  const { session, saved, openCapture, host, firmware } = setup({ loaded: false });
  await session.open();
  await session.openAttachment(saved.document.attachments[0]!);
  expect(openCapture).toHaveBeenCalledWith(expect.objectContaining({ name: 'old.profile.json' }));
  expect(host.readCapture).toHaveBeenCalledWith(saved.root, 'attachments/legacy.capture.json');
  expect(firmware.bootSession).not.toHaveBeenCalled();
  await session.start();
  await session.save();
  expect(host.save).toHaveBeenLastCalledWith(saved.root, '/private/card.img', saved.document.name);
});

test('a failed save keeps the active session, then Save As redirects future saves to the fork', async () => {
  const { session, host, saved } = setup();
  await session.open();
  await session.start();
  host.save.mockRejectedValueOnce(new Error('disk full'));
  await session.save();
  expect(session.saved()).toEqual(saved);
  expect(session.error()).toBe('disk full');
  const copy = document('/sessions/copy', 'Demo Copy');
  host.create.mockResolvedValueOnce(copy);
  await session.saveAs();
  expect(host.create).toHaveBeenCalledWith(expect.objectContaining({ fork: saved.root, card: '/private/card.img' }));
  await session.save();
  expect(host.save).toHaveBeenLastCalledWith(copy.root, '/private/card.img', copy.document.name);
});

test('closing or reverting a working card respects the discard choice', async () => {
  const { session, firmware, confirm } = setup({ confirm: false });
  await session.open();
  await session.start();
  await session.close();
  await session.revert();
  expect(firmware.closeSession).not.toHaveBeenCalled();
  expect(confirm).toHaveBeenCalledTimes(2);
  expect(session.card()).toBe('/private/card.img');
});

test('saving a DSP selection leaves the working card and the draft name alone', async () => {
  const { session, host, saved, firmware } = setup();
  await session.open();
  await session.start();
  session.setName('Draft name');
  const dsp = { module: 'some/fx', reportFolder: `dsp/${'a'.repeat(64)}` };
  const update = { ...saved, document: { ...saved.document, dsp } };
  host.saveDsp.mockResolvedValueOnce(update);
  const source = { folder: '/picked/report', sha256: 'b'.repeat(64) };
  await session.saveDsp(dsp.module, source);
  expect(host.saveDsp).toHaveBeenCalledWith(saved.root, dsp.module, source);
  expect(host.save).not.toHaveBeenCalled();
  expect(firmware.closeSession).not.toHaveBeenCalled();
  expect(session.saved()?.document.dsp).toEqual(dsp);
  expect(session.name()).toBe('Draft name');
  expect(session.card()).toBe('/private/card.img');

  host.open.mockResolvedValueOnce({ ...update, root: '/moved/demo' });
  await session.open('/moved/demo');
  expect(session.dspSession()?.document.dsp).toEqual(dsp);
  expect(session.dspSession()?.root).toBe('/moved/demo');
});

const slot = (checkpoint: string | null = null) => {
  const doc = document('/state/unsaved', 'Untitled Session');
  return { ...doc, document: { ...doc.document, checkpoint } };
};

test('a firmware makes a new unsaved session: a fresh card is mounted as fresh and the host tracks it for quit', async () => {
  const { session, host, firmware } = setup({ loaded: false });
  await session.startup({ syx: '/fw.syx', card: '/card.img', runtime: false }, false);
  expect(host.createUnsaved).toHaveBeenCalledWith({
    firmware: '/fw.syx',
    card: '/card.img',
    runtime: false,
    dsp: true,
  });
  const pin = firmware.bootSession.mock.calls[0]![0];
  expect(pin).toMatchObject({ card: '/private/card.img', fresh: true });
  expect(host.track).toHaveBeenLastCalledWith(null, null);
});

test('the checkpoint after the defaults saves the card and the session keeps the saved document', async () => {
  const { session, host, firmware } = setup();
  const created = slot();
  const checkpointed = slot('c'.repeat(64));
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  host.save.mockResolvedValue(checkpointed);
  firmware.bootSession.mockImplementation(async (pin) => {
    await pin.checkpoint?.();
    return true;
  });
  await session.newFromFirmware({ path: '/fw.syx' });
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', 'Untitled Session');
  expect(session.saved()).toBe(checkpointed);
  expect(host.track).toHaveBeenLastCalledWith('/state/unsaved', '/private/card.img');
});

test('a used card is mounted as not fresh', async () => {
  const { session, host, firmware } = setup();
  const used = slot('c'.repeat(64));
  host.open.mockResolvedValue(used);
  host.mount.mockResolvedValue([used, '/private/card.img']);
  await session.open('/state/unsaved');
  await session.start();
  expect(firmware.bootSession.mock.calls[0]![0].fresh).toBe(false);
});

test('a new firmware asks first only when the slot card changed since its checkpoint', async () => {
  const { session, host, confirm, firmware } = setup({ confirm: false });
  const created = slot('c'.repeat(64));
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await session.newFromFirmware({ path: '/one.syx' });
  expect(confirm).not.toHaveBeenCalled();
  host.changed.mockResolvedValue(false);
  expect(await session.newFromFirmware({ path: '/two.syx' })).toBe(true);
  expect(confirm).not.toHaveBeenCalled();
  host.changed.mockResolvedValue(true);
  host.createUnsaved.mockClear();
  expect(await session.newFromFirmware({ path: '/three.syx' })).toBe(false);
  expect(confirm).toHaveBeenCalledOnce();
  expect(host.createUnsaved).not.toHaveBeenCalled();
  expect(firmware.closeSession).toHaveBeenCalledTimes(1);
});

test('leaving the unsaved slot for another session checkpoints its card, and the slot is not a recent', async () => {
  const { session, host, sessions } = setup();
  const created = slot();
  host.createUnsaved.mockResolvedValue(created);
  host.mount.mockResolvedValue([created, '/private/card.img']);
  await session.newFromFirmware({ path: '/fw.syx' });
  expect(sessions.recent()).toEqual([]);
  await session.open('/sessions/demo');
  expect(host.save).toHaveBeenCalledWith('/state/unsaved', '/private/card.img', 'Untitled Session');
  expect(sessions.recent().map((r) => r.root)).toEqual(['/sessions/demo']);
});

test('the Runtime tick on an open session writes the document and restarts the session', async () => {
  const { session, host, firmware, saved } = setup();
  await session.open();
  await session.start();
  await session.setRuntime(false);
  expect(host.setRuntime).toHaveBeenCalledWith(saved.root, false);
  expect(firmware.setSessionRuntime).toHaveBeenCalledWith(false);
});

test('the start follows the plan: the last session opens and starts, a device session only selects its device', async () => {
  const device = { ...slot('c'.repeat(64)), root: '/sessions/dev' };
  device.document = {
    ...device.document,
    target: { kind: 'device', device: registry.runtimeIds[0]!, port: 'Digitone II' },
  };
  const { session, host, firmware, selectTarget, storage } = setup();
  await session.startup({ syx: null, card: null, runtime: null }, true);
  expect(firmware.bootSession).not.toHaveBeenCalled(); // no last session: idle
  storage.set('digikit.sessions.last', '/sessions/demo');
  await session.startup({ syx: null, card: null, runtime: null }, false);
  expect(host.open).not.toHaveBeenCalled(); // Auto-load is off
  await session.startup({ syx: null, card: null, runtime: null }, true);
  expect(firmware.bootSession).toHaveBeenCalledOnce();
  host.open.mockResolvedValue(device);
  storage.set('digikit.sessions.last', '/sessions/dev');
  await session.startup({ syx: null, card: null, runtime: null }, true);
  expect(firmware.bootSession).toHaveBeenCalledOnce();
  expect(selectTarget).toHaveBeenCalledWith({ kind: 'midi', port: 'Digitone II' });
});
