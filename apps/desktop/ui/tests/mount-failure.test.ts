import { WorkspaceMountError } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import fixture from './fixtures/mount-failures.json';
import { mountFailure } from '../src/host/mount-failure';

// The fixture is also read by the Rust test that serializes the host's `MountFailure`: the wire shape is pinned on both sides.
test('the host refusal { kind, message } becomes the typed error and any other failure stays as it is', () => {
  for (const wire of Object.values(fixture)) {
    const error = mountFailure(wire);
    expect(error).toBeInstanceOf(WorkspaceMountError);
    expect(error).toMatchObject({ kind: wire.kind, message: wire.message });
  }
  const bridge = new Error('ipc closed');
  expect(mountFailure(bridge)).toBe(bridge);
  expect(mountFailure('plain')).toBe('plain');
});
