import { readSessionDocument } from '@digi/workbench-core/host/session.ts';
import { expect, test } from 'vitest';
import fixture from './fixtures/session-documents.json';

// The Rust side reads the same fixture (apps/desktop/src-tauri/src/session/document/tests.rs): both must give the same fields.
test.each(['v1', 'v2'] as const)('the shared %s document reads as the expected fields', (name) => {
  const doc = readSessionDocument(fixture.documents[name]);
  const want = fixture.expect[name];
  expect({ schema: doc.schema, name: doc.name, target: doc.target, checkpoint: doc.checkpoint }).toEqual(want);
});

test('a document of another schema is refused', () => {
  expect(() => readSessionDocument({ ...fixture.documents.v2, schema: 'dk.session/9' })).toThrow();
});
