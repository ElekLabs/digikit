import { waitClock, type Clock } from '@digi/dk-session';

/** Press, hold, release (also when the press or the hold fails). */
export async function hold(
  send: (down: boolean, forPress: boolean) => Promise<unknown>,
  clock: Clock,
  holdMs: number,
  stalledPolls?: number,
): Promise<void> {
  try {
    await send(true, true);
    await waitClock(clock, holdMs, { stalledPolls });
  } finally {
    await send(false, false);
  }
}
