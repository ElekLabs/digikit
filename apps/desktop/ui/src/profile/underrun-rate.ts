// The underrun rate of the status bar. The emulator reports a count since the session began; the bar shows how often it happens now, as
// underruns per minute over the last minute. The shell keeps the readings between polls the way it keeps the last audio reading. Host tests:
// apps/desktop/ui/tests/profile/underrun-rate.test.ts.

/** One poll: the cumulative count and the session's wall clock (seconds) when it was read. */
export interface UnderrunReading {
  events: number;
  wall: number;
}

/** The span the rate is taken over, in seconds. */
export const UNDERRUN_WINDOW_S = 60;

/**
 * The readings after `next`, and the rate they give. The rate is the count's growth over the oldest reading in the window, per minute; there is
 * none until two readings are apart. A reading that goes back (a new session, a counter that restarted) or a missing one starts again.
 */
export function underrunRate(
  history: readonly UnderrunReading[],
  next: UnderrunReading | undefined,
): { history: UnderrunReading[]; perMinute: number | undefined } {
  const last = history[history.length - 1];
  if (!next || next.wall <= 0 || (last && (next.events < last.events || next.wall < last.wall))) {
    return { history: next && next.wall > 0 ? [next] : [], perMinute: undefined };
  }
  const kept = [...history, next];
  // keep the newest reading that is at least a window old (the window's start), and what is after it
  let start = 0;
  for (let i = 0; i < kept.length - 1; i++) if (next.wall - kept[i + 1]!.wall >= UNDERRUN_WINDOW_S) start = i + 1;
  const window = kept.slice(start);
  const first = window[0]!;
  const span = next.wall - first.wall;
  return { history: window, perMinute: span > 0 ? ((next.events - first.events) / span) * 60 : undefined };
}

/** "3 underruns/min", "0.5 underruns/min", "1 underrun/min". */
export function formatUnderrunRate(perMinute: number): string {
  const shown = perMinute >= 10 ? Math.round(perMinute) : Math.round(perMinute * 10) / 10;
  return `${shown} ${shown === 1 ? 'underrun' : 'underruns'}/min`;
}
