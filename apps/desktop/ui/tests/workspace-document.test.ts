import { readWorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import fixture from './fixtures/workspace-documents.json';

// The Rust side reads the same fixture (apps/desktop/src-tauri/src/workspace/document/tests.rs): both must give the same fields.
// v1 and legacy2 are the formats of the older name (`dk.session/1`, `dk.session/2`); current is `dk.workspace/2`.
test.each(['v1', 'legacy2', 'current'] as const)('the shared %s document reads as the expected fields', (name) => {
  const doc = readWorkspaceDocument(fixture.documents[name]);
  expect({
    schema: doc.schema,
    name: doc.name,
    target: doc.target,
    origin: doc.origin,
    checkpoint: doc.checkpoint,
  }).toEqual(fixture.expect[name]);
});

test('a document of another schema is refused', () => {
  expect(() => readWorkspaceDocument({ ...fixture.documents.current, schema: 'dk.workspace/9' })).toThrow();
});
