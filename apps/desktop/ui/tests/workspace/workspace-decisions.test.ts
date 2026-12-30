import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import {
  closeAsks,
  closePrompt,
  lastSeenText,
  lastSeenWrite,
  leaveVerdict,
  modelWarning,
  recoveryOffer,
  saveScope,
  targetWrite,
} from '../../src/workspace/workspace-decisions';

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

test("an empty workspace records nothing from the app target, whatever connects (its first target is the user's pick)", () => {
  const empty: WorkspaceDocument = { schema: 'dk.workspace/3', id: 'e', name: 'E' };
  expect(targetWrite(empty, { kind: 'midi', port: 'A' }, undefined)).toBeUndefined();
  expect(targetWrite(empty, { kind: 'midi', port: 'A' }, 'model-a')).toBeUndefined();
  expect(targetWrite(empty, { kind: 'emulator' }, undefined)).toBeUndefined();
  expect(modelWarning(empty, 'model-a'), 'no model to warn about').toBeUndefined();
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

test('Close, quit and switch ask about a mounted card or a changed document; the unsaved slot asks only a Close, and only when it holds something', () => {
  const state = { mounted: false, slot: false, changed: false, holds: false };
  for (const action of ['close', 'quit', 'open', 'replace'] as const) {
    expect(closeAsks({ ...state, mounted: true }, action)).toBe(true);
    expect(closeAsks({ ...state, changed: true }, action)).toBe(true);
    expect(closeAsks(state, action)).toBe(false);
    // the slot is written when it is left: only Close discards it
    expect(closeAsks({ ...state, slot: true, mounted: true, changed: true, holds: true }, action)).toBe(
      action === 'close',
    );
  }
  expect(
    closeAsks({ ...state, slot: true, changed: true }, 'close'),
    'a slot asks about what it holds (a target, an edit since it was opened), not about the folder',
  ).toBe(false);
  expect(closeAsks({ ...state, slot: true, holds: true }, 'close')).toBe(true);
});

test("closing asks Save, Don't Save or Cancel with the action named, or nothing; each answer leaves or stays as the save went", () => {
  const state = { mounted: false, slot: false, changed: true, holds: false, name: 'Demo' };
  expect(closePrompt({ ...state, changed: false }, 'close')).toBeUndefined();
  expect(closePrompt({ ...state, slot: true }, 'quit')).toBeUndefined();
  expect(closePrompt(state, 'quit')).toMatchObject({ save: 'Save', discard: "Don't Save" });
  expect(closePrompt(state, 'quit')?.message).toContain('quitting');
  expect(closePrompt(state, 'close')?.message).toContain('closing');
  expect(leaveVerdict('save', true)).toEqual({ leave: true, discardWorking: false });
  expect(leaveVerdict('save', false), 'a failed save loses nothing').toEqual({ leave: false, discardWorking: false });
  expect(leaveVerdict('discard', false)).toEqual({ leave: true, discardWorking: true });
  expect(leaveVerdict('cancel', true)).toEqual({ leave: false, discardWorking: false });
});

test('work in the working folder is offered only when it is newer than the saved folder, else deleted; none is nothing', () => {
  expect(recoveryOffer(undefined)).toBe('none');
  expect(recoveryOffer({ recoveredMs: 2000, savedMs: 1000 })).toBe('offer');
  expect(recoveryOffer({ recoveredMs: 900, savedMs: 1000 }), 'older than the folder').toBe('discard');
  expect(recoveryOffer({ recoveredMs: 1000, savedMs: 1000 }), 'not newer').toBe('discard');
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
