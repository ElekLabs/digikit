// What the inspector column says while the emulator shows nothing (apps/desktop/ui/src/layout/inspector-core.ts).
import { expect, test } from 'vitest';
import { inspectorNote } from '../../src/layout/inspector-core.ts';

test('a booting emulator is waited for, a stopped one is not running, an answering one needs no note', () => {
  expect(inspectorNote({ answers: false, starting: true })).toBe('Waiting for the emulator to start.');
  expect(inspectorNote({ answers: false, starting: false })).toBe('The emulator is not running.');
  expect(inspectorNote({ answers: true, starting: false })).toBeUndefined();
});
