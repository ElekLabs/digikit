import { expect, test, vi } from 'vitest';
import { settleWrites, type SlowChoice } from '../src/workspace-leave';
import { slowPrompt } from '../src/workspace-decisions';

test('settleWrites goes on at once when the writes end in time, and asks only when they do not', async () => {
  const ask = vi.fn<() => Promise<SlowChoice>>();
  const idleWithin = vi.fn().mockResolvedValue(true);
  expect(await settleWrites({ idleWithin, ask })).toBe('idle');
  expect(idleWithin).toHaveBeenCalledWith(30_000);
  expect(ask).not.toHaveBeenCalled();
});

test('settleWrites asks again after Keep Waiting, goes on after the leave button, and stops at Cancel', async () => {
  const idleWithin = vi.fn().mockResolvedValue(false);
  const ask = vi.fn<() => Promise<SlowChoice>>().mockResolvedValueOnce('wait').mockResolvedValueOnce('leave');
  expect(await settleWrites({ idleWithin, ask })).toBe('anyway');
  expect(idleWithin).toHaveBeenCalledTimes(2);
  ask.mockResolvedValueOnce('cancel');
  expect(await settleWrites({ idleWithin, ask })).toBe('cancel');
  idleWithin.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
  ask.mockResolvedValueOnce('wait');
  expect(await settleWrites({ idleWithin, ask, ms: 5 })).toBe('idle');
  expect(idleWithin).toHaveBeenLastCalledWith(5);
});

test('the prompt names the action that goes on anyway', () => {
  expect(slowPrompt('quit')).toEqual({
    message: 'Saving is taking too long.',
    leave: 'Quit Anyway',
    wait: 'Keep Waiting',
  });
  expect(slowPrompt('close').leave).toBe('Close Anyway');
});
