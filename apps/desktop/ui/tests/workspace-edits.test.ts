import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import {
  withAttachment,
  withDsp,
  withDspModule,
  withEmulator,
  withFirmwarePath,
  withFollow,
  withLastSeen,
  withName,
  withRestoreCheckpoint,
  withRuntime,
  withSavedCard,
  withTarget,
  withoutResume,
} from '../src/workspace-edits';

const sha = (c: string) => c.repeat(64);
const emulator = {
  firmware: { path: '/f.syx', sha256: sha('a'), runtime: true, dsp: true, imageSha256: sha('b') as string | null },
  restoreCheckpoint: true,
  card: { origin: 'built' as const, checkpoint: null as string | null },
};
const both: WorkspaceDocument = {
  schema: 'dk.workspace/3',
  id: 'w',
  name: 'W',
  device: 'model-a',
  target: 'emulator',
  emulator,
  hardware: { port: 'A' },
  attachments: [],
};
const { emulator: _none, ...rest } = both;
const bench: WorkspaceDocument = { ...rest, target: 'hardware' };

test('a target switch keeps both sections, and the emulator and a port need what they say', () => {
  const onDevice = withTarget(both, 'hardware', 'B');
  expect(onDevice).toMatchObject({ target: 'hardware', hardware: { port: 'B' }, emulator });
  expect(withTarget(onDevice, 'emulator')).toMatchObject({ target: 'emulator', hardware: { port: 'B' } });
  // no port given: the section's port stays; a blank port is no port
  expect(withTarget(withTarget(both, 'emulator'), 'hardware').hardware?.port).toBe('A');
  expect(withTarget(both, 'hardware', ' ').hardware?.port).toBe('A');
  // the first time needs a port; the emulator needs its section
  const emulatorOnly: WorkspaceDocument = { ...both, hardware: undefined };
  expect(withTarget(emulatorOnly, 'hardware')).toBe(emulatorOnly);
  expect(withTarget(emulatorOnly, 'hardware', 'C').hardware).toEqual({ port: 'C' });
  expect(withTarget(bench, 'emulator')).toBe(bench);
});

test('last seen is kept in the hardware section; a workspace without one keeps nothing', () => {
  const seen = { os: '1.12', at: 'now' };
  expect(withLastSeen(both, seen).hardware).toEqual({ port: 'A', lastSeen: seen });
  const emulatorOnly: WorkspaceDocument = { ...both, hardware: undefined };
  expect(withLastSeen(emulatorOnly, seen)).toBe(emulatorOnly);
});

test('the runtime and DSP choices drop the image pin; the restore choice and the pin of a hardware workspace need the emulator', () => {
  expect(withRuntime(both, false).emulator?.firmware).toMatchObject({ runtime: false, dsp: true, imageSha256: null });
  expect(withDsp(both, false).emulator?.firmware).toMatchObject({ runtime: true, dsp: false, imageSha256: null });
  expect(withRestoreCheckpoint(both, false).emulator?.restoreCheckpoint).toBe(false);
  for (const edit of [withRuntime(bench, true), withDsp(bench, true), withRestoreCheckpoint(bench, true)])
    expect(edit).toBe(bench);
});

test('the DSP module keeps its report folder only for the same module', () => {
  const folder = `dsp/${sha('c')}`;
  const withReport = withDspModule(both, 'some/fx', folder);
  expect(withReport.dsp).toEqual({ module: 'some/fx', reportFolder: folder });
  expect(withDspModule(withReport, 'some/fx').dsp?.reportFolder).toBe(folder);
  expect(withDspModule(withReport, 'other/fx').dsp).toEqual({ module: 'other/fx' });
});

test('an attachment is added once by its path', () => {
  const entry = { name: 'a.wav', kind: 'audio' as const, path: 'attachments/a.wav' };
  const one = withAttachment(both, entry);
  expect(one.attachments).toEqual([entry]);
  expect(withAttachment(one, { ...entry, name: 'again.wav' })).toBe(one);
});

test('the emulator section is added once, and a name is trimmed and never emptied', () => {
  expect(withEmulator(bench, emulator).emulator).toBe(emulator);
  expect(withEmulator(both, { ...emulator, restoreCheckpoint: false })).toBe(both);
  expect(withName(both, '  New  ').name).toBe('New');
  expect(withName(both, '   ')).toBe(both);
  expect(withName(both, 'W')).toBe(both);
});

test('dropping the resume, following a build and locating the firmware change what they say', () => {
  const resume = { overlay: sha('d'), token: 't', main: 'm', core: 'c', savedMs: 1 };
  const resumed = { ...both, emulator: { ...emulator, resume } };
  expect(withoutResume(resumed).emulator).toEqual(emulator);
  expect(withoutResume(both)).toBe(both);
  expect(withFollow(both, sha('e'), 'model-b')).toMatchObject({
    device: 'model-b',
    emulator: { firmware: { sha256: sha('e'), imageSha256: null } },
  });
  expect(withFirmwarePath(both, '/moved.syx').emulator?.firmware.path).toBe('/moved.syx');
  expect(withFirmwarePath(both, '/f.syx')).toBe(both);
});

test('a save gives the document its card state and leaves the edits made meanwhile', () => {
  const edited = {
    ...both,
    name: 'Edited',
    emulator: { ...emulator, firmware: { ...emulator.firmware, imageSha256: null } },
  };
  const resume = { overlay: sha('d'), token: 't', main: 'm', core: 'c', savedMs: 1 };
  const written: WorkspaceDocument = {
    ...both,
    emulator: { ...emulator, card: { ...emulator.card, checkpoint: sha('d') }, resume },
  };
  const result = withSavedCard(edited, written);
  expect(result.name).toBe('Edited');
  expect(result.emulator).toMatchObject({ card: { checkpoint: sha('d') }, resume });
  expect(result.emulator?.firmware.imageSha256).toBe(sha('b'));
  // a runtime edit since the save: the pin belongs to the old choice
  const choice = withSavedCard(withRuntime(edited, false), written);
  expect(choice.emulator?.firmware.imageSha256).toBeNull();
  expect(withSavedCard(bench, written)).toBe(bench);
});
