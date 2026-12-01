import { expect, onTestFinished, test, vi } from 'vitest';
import { AUTOSAVE_MS, createAutosave } from '../src/workspace-autosave';

test('it asks to save every interval when ready, never twice at once, and stops when told', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  let ready = false;
  let finish!: () => void;
  const save = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
  const stop = createAutosave({ ready: () => ready, save });

  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS);
  expect(save).not.toHaveBeenCalled();
  ready = true;
  await vi.advanceTimersByTimeAsync(AUTOSAVE_MS);
  expect(save).toHaveBeenCalledOnce();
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
