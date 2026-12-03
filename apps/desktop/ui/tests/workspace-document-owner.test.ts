import type { SavedWorkspace, WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { createRoot } from 'solid-js';
import { expect, test } from 'vitest';
import { createWorkspaceDocument } from '../src/workspace-document';
import { withLastSeen, withName, withoutResume } from '../src/workspace-edits';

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
  attachments: [],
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

test('a save makes what was written the saved copy; edits made while it ran stay changed', () => {
  const document = owner();
  document.open(workspace);
  const sent = withName(base, 'First');
  document.edit(() => sent);
  const written = { root: '/w', document: { ...sent, id: 'w' } };
  document.markSaved(written, sent);
  expect(document.changed()).toBe(false);
  expect(document.workspace()).toBe(written);

  const first = withName(sent, 'Second');
  document.edit(() => first);
  document.edit((doc) => withName(doc, 'Third')); // while the save of `first` runs
  const checkpoint = 'c'.repeat(64);
  const card = { ...first, emulator: { ...emulator, card: { ...emulator.card, checkpoint } } };
  document.markSaved({ root: '/w', document: card }, first);
  expect(document.changed()).toBe(true);
  expect(document.current()?.name).toBe('Third');
  expect(document.current()?.emulator?.card.checkpoint).toBe(checkpoint);
  expect(document.saved()?.name).toBe('Second');
});

test('a save for another workspace changes nothing', () => {
  const document = owner();
  document.open(workspace);
  document.markSaved({ root: '/other', document: withName(base, 'X') }, base);
  expect(document.saved()?.name).toBe('W');
  document.close();
  expect(document.workspace()).toBeUndefined();
  expect(document.changed()).toBe(false);
});
