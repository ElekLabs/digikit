import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import {
  closeAsks,
  lastSeenText,
  lastSeenWrite,
  modelWarning,
  saveScope,
  targetWrite,
} from '../src/workspace-decisions';

const emulator = {
  firmware: { path: '/f.syx', sha256: 'a'.repeat(64), runtime: true, dsp: true, imageSha256: null },
  restoreCheckpoint: true,
  card: { origin: 'built' as const, checkpoint: null },
};
const doc = (patch: Partial<WorkspaceDocument>): WorkspaceDocument => ({
  schema: 'dk.workspace/3',
  id: 'w',
  name: 'W',
  device: 'model-a',
  target: 'emulator',
  emulator,
  attachments: [],
  ...patch,
});

test('the document records a selected device once it is identified, and a switch back to the emulator', () => {
  const both = doc({ target: 'emulator', hardware: { port: 'A' } });
  expect(targetWrite(both, { kind: 'midi', port: 'A' }, undefined)).toBeUndefined();
  expect(targetWrite(both, { kind: 'midi', port: 'A' }, 'model-a')).toEqual({ kind: 'hardware', port: 'A' });
  expect(targetWrite(both, { kind: 'midi', port: 'B' }, 'model-a')).toEqual({ kind: 'hardware', port: 'B' });
  const onHardware = { ...both, target: 'hardware' as const };
  expect(targetWrite(onHardware, { kind: 'midi', port: 'A' }, 'model-a')).toBeUndefined();
  expect(targetWrite(onHardware, { kind: 'emulator' }, undefined)).toEqual({ kind: 'emulator' });
  expect(targetWrite(both, { kind: 'emulator' }, undefined)).toBeUndefined();
});

test('a device of another model is never recorded as the workspace target', () => {
  const both = doc({ target: 'emulator', hardware: { port: 'A' } });
  expect(targetWrite(both, { kind: 'midi', port: 'A' }, 'model-b')).toBeUndefined();
  expect(targetWrite(both, { kind: 'midi', port: 'A' }, 'model-a')).toEqual({ kind: 'hardware', port: 'A' });
});

test('last seen is written only while the target is the device', () => {
  const facts = { model: 'model-a', os: '1.0' };
  const onEmulator = doc({ target: 'emulator', hardware: { port: 'A' } });
  expect(lastSeenWrite(onEmulator, facts, new Date(0))).toBeUndefined();
  expect(lastSeenWrite({ ...onEmulator, target: 'hardware' }, facts, new Date(0))).toMatchObject({ os: '1.0' });
});

test('a workspace without an emulator section never records the emulator as its target', () => {
  const bench = doc({ target: 'hardware', emulator: undefined, hardware: { port: 'A' } });
  expect(targetWrite(bench, { kind: 'emulator' }, undefined)).toBeUndefined();
  expect(targetWrite(bench, { kind: 'midi', port: 'A' }, 'model-a')).toBeUndefined();
});

test('Save writes the card whenever one is mounted and the running state only while the emulator runs', () => {
  expect(saveScope({ mounted: false, emulatorRunning: false })).toEqual({ card: false, resume: false });
  expect(saveScope({ mounted: true, emulatorRunning: false })).toEqual({ card: true, resume: false });
  expect(saveScope({ mounted: true, emulatorRunning: true })).toEqual({ card: true, resume: true });
  expect(saveScope({ mounted: false, emulatorRunning: true })).toEqual({ card: false, resume: false });
});

test('Close asks about a mounted card, except the unsaved slot, and about an edited name without one', () => {
  expect(closeAsks({ mounted: true, slot: false, nameEdited: false })).toBe(true);
  expect(closeAsks({ mounted: true, slot: true, nameEdited: true })).toBe(false);
  expect(closeAsks({ mounted: false, slot: false, nameEdited: true })).toBe(true);
  expect(closeAsks({ mounted: false, slot: false, nameEdited: false })).toBe(false);
});

test('a connected device of another model gives the warning and no last-seen record', () => {
  const bench = doc({ target: 'hardware', emulator: undefined, hardware: { port: 'A' } });
  expect(modelWarning(bench, 'model-b')).toBe('Workspace is for MODEL-A.');
  expect(modelWarning(bench, 'model-a')).toBeUndefined();
  expect(modelWarning(bench, undefined)).toBeUndefined();
  expect(lastSeenWrite(bench, { model: 'model-b', os: '1.0' }, new Date(0))).toBeUndefined();
});

test('the last-seen record is written when the device shows something new, and only then', () => {
  const bench = doc({ target: 'hardware', hardware: { port: 'A' } });
  const now = new Date('2026-12-03T10:00:00Z');
  const seen = lastSeenWrite(bench, { model: 'model-a', os: '1.12', runtime: '0.5.2', imageId: 'ab' }, now);
  expect(seen).toEqual({ os: '1.12', runtime: '0.5.2', imageId: 'ab', at: '2026-12-03T10:00:00.000Z' });
  const known = doc({ target: 'hardware', hardware: { port: 'A', lastSeen: seen } });
  expect(lastSeenWrite(known, { model: 'model-a', os: '1.12', runtime: '0.5.2', imageId: 'ab' }, now)).toBeUndefined();
  expect(lastSeenWrite(known, { model: 'model-a', os: '1.12', runtime: '0.5.3', imageId: 'ab' }, now)).toMatchObject({
    runtime: '0.5.3',
  });
  expect(lastSeenText(seen)).toBe('OS 1.12 · Runtime 0.5.2');
  expect(lastSeenText(undefined)).toBeUndefined();
});
