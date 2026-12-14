import type { SavedWorkspace, WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { createRoot } from 'solid-js';
import { expect, test } from 'vitest';
import { createWorkspaceDocument } from '../../src/workspace/workspace-document';
import { withDsp, withLastSeen, withName, withoutImagePin, withoutResume } from '../../src/workspace/workspace-edits';

const emulator = {
  firmware: { path: '/f.syx', sha256: 'a'.repeat(64), runtime: true, dsp: true, imageSha256: null },
  restoreCheckpoint: true,
  card: { origin: 'built' as const, checkpoint: null },
};
const base: WorkspaceDocument = {
  schema: 'dk.workspace/3',
  id: 'w',
  name: 'W',
  device: 'model-a',
  target: 'hardware',
  emulator,
  hardware: { port: 'A' },
};
const workspace: SavedWorkspace = { root: '/w', document: base };
const owner = () => createRoot(() => createWorkspaceDocument());

test('a document is changed when its content differs from the saved copy, and an edit that changes nothing leaves it', () => {
  const document = owner();
  expect(document.changed()).toBe(false);
  document.open(workspace);
  expect(document.workspace()).toBe(workspace);
  expect(document.changed()).toBe(false);
  document.edit((doc) => withName(doc, 'W'));
  expect(document.workspace()).toBe(workspace);
  document.edit((doc) => withName(doc, 'Other'));
  expect(document.changed()).toBe(true);
  expect(document.saved()?.name).toBe('W'); // nothing touches the saved copy on an edit
  document.edit((doc) => withName(doc, 'W'));
  expect(document.changed(), 'edited back').toBe(false);
});

test('what a device showed and the saved running state never mark the document changed', () => {
  const document = owner();
  document.open(workspace);
  document.edit((doc) => withLastSeen(doc, { os: '1.12', at: 'now' }));
  expect(document.current()?.hardware?.lastSeen).toBeDefined();
  expect(document.changed()).toBe(false);
  const resume = { overlay: 'b'.repeat(64), token: 't', main: 'm', core: 'c', savedMs: 1 };
  document.open({ root: '/w', document: { ...base, emulator: { ...emulator, resume } } });
  document.edit(withoutResume);
  expect(document.changed()).toBe(false);
  // a real edit counts, with the facts alongside
  document.edit((doc) => withName(doc, 'Other'));
  expect(document.changed()).toBe(true);
});

test('a save makes the sent document, with the machine fields as written, the saved copy; edits made while it ran stay changed', () => {
  const document = owner();
  document.open(workspace);
  const sent = withName(base, 'First');
  document.edit(() => sent);
  document.markSaved({ root: '/w' }, sent);
  expect(document.changed()).toBe(false);
  expect(document.saved()).toBe(sent);

  const first = withName(sent, 'Second');
  document.edit(() => first);
  document.edit((doc) => withName(doc, 'Third')); // while the save of `first` runs
  const checkpoint = 'c'.repeat(64);
  document.markSaved({ root: '/w', machine: { checkpoint, imageSha256: null } }, first);
  expect(document.changed()).toBe(true);
  expect(document.current()?.name).toBe('Third');
  expect(document.current()?.emulator?.card.checkpoint).toBe(checkpoint);
  expect(document.saved()?.name).toBe('Second');
  expect(document.saved()?.emulator?.card.checkpoint).toBe(checkpoint);
});

test('a save that races an edit of the DSP choice keeps the edit and takes the checkpoint', () => {
  const document = owner();
  document.open(workspace);
  const sent = document.current()!;
  document.edit((doc) => withDsp(doc, !doc.emulator!.firmware.dsp)); // while the save runs
  const edited = document.current()!;
  const checkpoint = 'c'.repeat(64);
  const image = 'd'.repeat(64);
  document.markSaved({ root: '/w', machine: { checkpoint, imageSha256: image } }, sent);
  // the edit survives, and the machine fields are the save's whatever the edit did to the image pin
  expect(document.current()?.emulator?.firmware.dsp).toBe(edited.emulator!.firmware.dsp);
  expect(document.current()?.emulator?.card.checkpoint).toBe(checkpoint);
  expect(document.current()?.emulator?.firmware.imageSha256).toBe(image);
  expect(document.changed()).toBe(true);
});

test("a save that races a page edit of a machine field keeps the page's edit", () => {
  const document = owner();
  document.open({
    root: '/w',
    document: { ...base, emulator: { ...emulator, firmware: { ...emulator.firmware, imageSha256: 'b'.repeat(64) } } },
  });
  const sent = document.current()!;
  document.edit(withoutImagePin); // while the save runs
  document.markSaved({ root: '/w', machine: { checkpoint: 'c'.repeat(64), imageSha256: 'e'.repeat(64) } }, sent);
  expect(document.current()?.emulator?.firmware.imageSha256).toBeNull();
  expect(document.current()?.emulator?.card.checkpoint).toBe('c'.repeat(64));
  expect(document.saved()?.emulator?.firmware.imageSha256).toBe('e'.repeat(64));
});

test('card-only work is a newer copy but not an edit', () => {
  const document = owner();
  document.open(workspace);
  document.edit((doc) => ({
    ...doc,
    emulator: { ...doc.emulator!, card: { ...doc.emulator!.card, checkpoint: 'c'.repeat(64) } },
  }));
  expect(document.changed()).toBe(false);
  expect(document.newer()).toBe(true);
});

test('a save for another workspace changes nothing', () => {
  const document = owner();
  document.open(workspace);
  document.markSaved({ root: '/other' }, base);
  expect(document.saved()?.name).toBe('W');
  document.close();
  expect(document.workspace()).toBeUndefined();
  expect(document.changed()).toBe(false);
});
