import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import {
  withDsp,
  withDspModule,
  withEmulator,
  withFirmwarePath,
  withFirstTarget,
  withFollow,
  withLastSeen,
  withName,
  withNewCard,
  withRestoreCheckpoint,
  withRuntime,
  withTarget,
  withoutResume,
} from '../../src/workspace/workspace-edits';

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

test('a new card sets the base and clears the checkpoint and the running state together; the same base again changes nothing', () => {
  const used: WorkspaceDocument = {
    ...both,
    emulator: {
      ...emulator,
      card: { origin: 'built', baseSha256: sha('1'), checkpoint: sha('c') },
      resume: { overlay: sha('c'), token: 't'.repeat(32), main: sha('d'), core: 'core', savedMs: 1 },
    },
  };
  const replaced = withNewCard(used, sha('2'));
  expect(replaced.emulator?.card).toEqual({ origin: 'imported', baseSha256: sha('2'), checkpoint: null });
  expect(replaced.emulator?.resume).toBeUndefined();
  expect(replaced.emulator?.firmware).toBe(used.emulator?.firmware);
  expect(withNewCard(replaced, sha('2'))).toBe(replaced);
  // a workspace with no emulator section has no card
  expect(withNewCard(bench, sha('2'))).toBe(bench);
});

test('the first target of an empty workspace sets its device and target section in one edit, and a workspace that has a target is left as it is', () => {
  const empty: WorkspaceDocument = { schema: 'dk.workspace/3', id: 'e', name: 'E' };
  expect(withFirstTarget(empty, 'model-a', { emulator })).toEqual({
    ...empty,
    device: 'model-a',
    target: 'emulator',
    emulator,
  });
  expect(withFirstTarget(empty, 'model-a', { port: 'P' })).toEqual({
    ...empty,
    device: 'model-a',
    target: 'hardware',
    hardware: { port: 'P' },
  });
  expect(withFirstTarget(both, 'model-b', { port: 'P' })).toBe(both);
});
