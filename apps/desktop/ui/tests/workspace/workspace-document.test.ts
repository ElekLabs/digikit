import {
  emulatorOf,
  forkedDocument,
  NoEmulatorError,
  readWorkspaceDocument,
  readWorkspaceWritten,
} from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import { newerCopy, userEdited } from '../../src/workspace/workspace-machine';
import fixture from '../fixtures/workspace-documents.json';

// The Rust side reads the same fixture (apps/desktop/src-tauri/src/workspace/document/tests.rs): both must give the same fields.
// Every field of the expected document is compared.
test.each(Object.keys(fixture.documents) as (keyof typeof fixture.documents)[])(
  'the shared %s document reads as the expected document in every field',
  (name) => {
    expect(readWorkspaceDocument(fixture.documents[name])).toEqual(fixture.expect[name]);
  },
);

test.each(Object.keys(fixture.refused) as (keyof typeof fixture.refused)[])(
  'the shared %s document is refused',
  (name) => {
    expect(() => readWorkspaceDocument(fixture.refused[name])).toThrow();
  },
);

test('fields the format does not name are not carried through', () => {
  const doc = readWorkspaceDocument({
    ...fixture.documents.full,
    future: 1,
    emulator: { ...fixture.documents.full.emulator, future: 2 },
  });
  expect(doc).toEqual(fixture.expect.full);
});

test('a target without its section is refused', () => {
  const { hardware: _h, ...noHardware } = fixture.documents.full;
  expect(() => readWorkspaceDocument(noHardware)).toThrow();
  expect(() => readWorkspaceDocument({ ...fixture.documents.hardwareOnly, target: 'emulator' })).toThrow();
});

test('the emulator section of a hardware-only workspace is a typed error', () => {
  expect(() => emulatorOf(readWorkspaceDocument(fixture.documents.hardwareOnly))).toThrow(NoEmulatorError);
});

test('Save As copies the card, so nothing resumes on the copy and the original keeps its captures and report', () => {
  const doc = readWorkspaceDocument({
    ...fixture.documents.full,
    dsp: { module: 'some/fx', reportFolder: `dsp/${'b'.repeat(64)}` },
  });
  const copy = forkedDocument(doc, 'new-id', 'Copy');
  expect([copy.id, copy.name]).toEqual(['new-id', 'Copy']);
  expect(copy.emulator?.resume).toBeUndefined();
  expect(copy.emulator?.card).toEqual(doc.emulator?.card);
  expect(copy.dsp).toEqual({ module: 'some/fx' });
});

test('Save As of a workspace without an emulator keeps its report with it', () => {
  const doc = readWorkspaceDocument({
    ...fixture.documents.hardwareOnly,
    dsp: { module: 'some/fx', reportFolder: `dsp/${'b'.repeat(64)}` },
  });
  expect(forkedDocument(doc, 'new-id', 'Copy')).toEqual({ ...doc, id: 'new-id', name: 'Copy' });
});

/** `base` with each `set` path replaced (null removes the field), as the shared cases say. */
function changed(base: unknown, set: Record<string, unknown>) {
  const copy = structuredClone(base) as Record<string, unknown>;
  for (const [path, value] of Object.entries(set)) {
    const keys = path.split('.');
    const last = keys.pop()!;
    const parent = keys.reduce((at, key) => at[key] as Record<string, unknown>, copy);
    if (value === null) delete parent[last];
    else parent[last] = value;
  }
  return readWorkspaceDocument(copy);
}

// The Rust side runs the same cases (`working/tests.rs`): a machine field list that drifts on either side fails a case.
test.each(fixture.changes)('a document with $name: user edited $edited, newer copy $newer', (change) => {
  const base = readWorkspaceDocument(fixture.expect.full);
  const other = changed(fixture.expect.full, change.set);
  expect(userEdited(base, other)).toBe(change.edited);
  expect(newerCopy(base, other)).toBe(change.newer);
});

test('what a persist answers is the machine fields, checked as the host reads them', () => {
  const resume = { overlay: 'b'.repeat(64), token: 't', main: 'm', core: 'c', savedMs: 1 };
  expect(
    readWorkspaceWritten({ root: '/r', machine: { checkpoint: 'b'.repeat(64), resume, imageSha256: null } }),
  ).toEqual({
    root: '/r',
    machine: { checkpoint: 'b'.repeat(64), resume, imageSha256: null },
  });
  expect(readWorkspaceWritten({ root: '/r' })).toEqual({ root: '/r' });
  expect(() => readWorkspaceWritten({ root: '/r', machine: { checkpoint: 'xyz', imageSha256: null } })).toThrow();
});
