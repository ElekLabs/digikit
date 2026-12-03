import { emulatorOf, NoEmulatorError, readWorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import fixture from './fixtures/workspace-documents.json';

// The Rust side reads the same fixture (apps/desktop/src-tauri/src/workspace/document/tests.rs): both must give the same fields.
// v1 and legacy2 are the formats of the older name (`dk.session/1`, `dk.session/2`); v2 and current are `dk.workspace/2`; full and
// hardwareOnly are `dk.workspace/3`. Every field of the expected document is compared.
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
