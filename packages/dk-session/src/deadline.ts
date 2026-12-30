// A deadline on a Clock: the one place a bulk wait turns "N ms" into "until the clock reads T", on whichever clock the link keeps.
import { DEFAULT_STALLED_POLLS, forwardMeter, stuckGuard, type Clock } from './waits.ts';

export interface Deadline {
  /** Clock ms left, from a fresh reading (zero or less once past). Throws when the clock stands still for the hang window. */
  left(): Promise<number>;
}

/**
 * A deadline `ms` of clock time from now, counting forward movement only (a reset or restore that drops the clock adds nothing). On an emulated clock it ends by emulated time, so a slow host never shortens it; when that clock stops moving
 * (a paused or halted emulator, the DSP stopped under a frame clock) `left` throws "emulator made no progress" after `stalledPolls` readings instead of
 * waiting for ever. On the wall clock the guard never trips.
 */
export async function deadline(
  clock: Clock,
  ms: number,
  what: string,
  stalledPolls = DEFAULT_STALLED_POLLS,
): Promise<Deadline> {
  const moved = forwardMeter();
  moved(await clock.now());
  const guard = stuckGuard(`${what}: emulator made no progress`, stalledPolls, clock);
  return {
    async left() {
      const now = await clock.now();
      await guard(now);
      return ms - moved(now);
    },
  };
}
