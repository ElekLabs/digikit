import { createRoot } from 'solid-js';
import { expect, onTestFinished, test } from 'vitest';
import type { Draft } from '../src/session/command';
import { createDraftDialog } from '../src/session/draft-dialog';

const draft: Draft = { kind: 'emulator', firmware: '/f.syx', saveTo: 'slot', name: 'N' };
const made = () => createRoot((dispose) => (onTestFinished(dispose), createDraftDialog()));

test('the dialog is open while its question is pending, and its answer is the dialog result', async () => {
  const dialog = made();
  expect(dialog.open()).toBe(false);
  const asked = dialog.ask(new AbortController().signal);
  expect(dialog.open()).toBe(true);
  dialog.answer(draft);
  expect(await asked).toEqual(draft);
  expect(dialog.open()).toBe(false);
});

test('a dismissal answers null, and an answer with no question pending does nothing', async () => {
  const dialog = made();
  dialog.answer(draft);
  const asked = dialog.ask(new AbortController().signal);
  dialog.answer(null);
  expect(await asked).toBeNull();
  expect(dialog.open()).toBe(false);
});

test('an abort of the run cancels the question and closes the dialog, and a run already aborted never opens it', async () => {
  const dialog = made();
  const ctrl = new AbortController();
  const asked = dialog.ask(ctrl.signal);
  ctrl.abort();
  expect(await asked).toBeNull();
  expect(dialog.open()).toBe(false);
  ctrl.abort();
  expect(await dialog.ask(ctrl.signal)).toBeNull();
  expect(dialog.open()).toBe(false);
});
