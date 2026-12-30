import assert from 'node:assert/strict';
import { afterEach, beforeEach, test, vi } from 'vitest';
import { emulatorClock, freeClock } from '../src/emulated-clock.ts';
import { MS } from '../src/session-policy.ts';

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

test('emulatorClock steps a paused daemon and waits on a free one', async () => {
  let mode = 'paused';
  const steps: number[] = [];
  const clock = emulatorClock({
    status: async () => ({ mode, elapsed: 0 }),
    watchStatus: async () => ({ mode, elapsed: 0 }),
    client: { runUntil: async ({ elapsed }: { elapsed: number }) => void steps.push(elapsed) },
  } as never);
  await clock.pause(2);
  assert.deepEqual(steps, [2 * MS]);
  mode = 'free';
  const free = clock.pause(100);
  await vi.advanceTimersByTimeAsync(100);
  await free;
  assert.deepEqual(steps, [2 * MS]);
});

test('a clock wait is declared to the session while it is pending, and only then', async () => {
  const pending: Array<string | undefined> = [];
  let open: string | undefined;
  const session = {
    status: async () => ({ mode: 'free', elapsed: 0 }),
    awaitingGuest: async <T>(what: string, work: () => Promise<T>): Promise<T> => {
      open = what;
      try {
        return await work();
      } finally {
        open = undefined;
      }
    },
  };
  const clock = freeClock(session as never);
  const wait = clock.pause(100);
  pending.push(open);
  await vi.advanceTimersByTimeAsync(100);
  await wait;
  pending.push(open);
  assert.deepEqual(pending, ['emulated-clock wait', undefined]);
});
