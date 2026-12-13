// The one rule for "the emulator stopped": count answered looks in a row that show no change. Never seconds: a slow reply, or a host
// under load, adds no look and trips nothing. The emulator session's watchdog and the waits of dk-session (which run without a session) share it.

/** The unanswered-poll limit (M) is this many times the stalled-poll limit: a loaded host answers late but a stalled one answers, so a daemon needs longer to be called deadlocked than stalled. */
export const UNANSWERED_FACTOR = 1.5;

/** M, the polls in a row that may get no reply at all, for a stalled-poll limit `stalled`. The one place the factor is applied. */
export function unansweredLimit(stalled: number): number {
  return Math.ceil(stalled * UNANSWERED_FACTOR);
}

/**
 * Counts consecutive looks at the same progress key. `look(key)` returns the count of the current run of equal keys (0 on a change, and for
 * the first look, which only sets the baseline); `trips(limit)` is the rule. A look that failed or got no answer is not a look.
 */
export class StallCounter {
  #key: string | undefined;
  #stalled = 0;
  #unanswered = 0;

  /** Record one answered look; returns how many looks in a row showed the same key. */
  look(key: string): number {
    if (this.#key === undefined || key !== this.#key) {
      this.#key = key;
      this.#stalled = 0;
    } else {
      this.#stalled += 1;
    }
    return this.#stalled;
  }

  /** The count of the current run (0 after a change). */
  get stalled(): number {
    return this.#stalled;
  }

  /** A poll fell due while the last one had no reply yet; returns how many polls in a row went unanswered. */
  miss(): number {
    this.#unanswered += 1;
    return this.#unanswered;
  }

  /** A reply arrived, however late and even an error: the daemon is alive. */
  reply(): void {
    this.#unanswered = 0;
  }

  /** The emulator was idle on purpose (paused with nothing to wait for): the run starts again and the next look is a baseline. */
  idle(): void {
    this.#stalled = 0;
  }
}
