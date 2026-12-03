import { createRoot, createSignal } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import { AUTOSAVE_EDIT_MS, AUTOSAVE_MS, createAutosave } from '../src/workspace-autosave';

/** An autosave inside a reactive root, with an `edit` the test makes. */
function setup(options: { ready?: () => boolean; save: (why: 'edit' | 'tick') => Promise<void> }) {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const [edits, edit] = createSignal(0);
  const stop = createRoot((dispose) => {
    onTestFinished(dispose);
    return createAutosave({ ready: options.ready ?? (() => true), save: options.save, edited: edits });
  });
  return { stop, edit: () => edit((n) => n + 1) };
}

test('it asks to save every interval when ready, never twice at once, and stops when told', async () => {
  let ready = false;
  let finish!: () => void;
  const save = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
  const { stop } = setup({ ready: () => ready, save });

  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS);
  expect(save).not.toHaveBeenCalled();
  ready = true;
  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS);
  expect(save).toHaveBeenCalledExactlyOnceWith('tick');
  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS); // the first save still runs
  expect(save).toHaveBeenCalledOnce();
  finish();
  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS);
  expect(save).toHaveBeenCalledTimes(2);
  stop();
  finish();
  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS * 3);
  expect(save).toHaveBeenCalledTimes(2);
});

test('an edit saves a few seconds after the last edit, and an edit during a save makes one more when it is done', async () => {
  let finish!: () => void;
  const save = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
  const { edit } = setup({ save });
  edit();
  await vi.advanceTimersByTimeAsync(AUTOSAVE_EDIT_MS - 1000);
  edit(); // the wait starts again
  await vi.advanceTimersByTimeAsync(AUTOSAVE_EDIT_MS - 1);
  expect(save).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(save).toHaveBeenCalledExactlyOnceWith('edit');
  edit();
  await vi.advanceTimersByTimeAsync(AUTOSAVE_EDIT_MS);
  expect(save, 'one runs at a time').toHaveBeenCalledOnce();
  finish();
  await vi.advanceTimersByTimeAsync(0);
  expect(save).toHaveBeenCalledTimes(2);
});
