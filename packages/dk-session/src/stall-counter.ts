// The one rule for "the emulator stopped": count answered looks in a row that show no change. Never seconds: a slow reply, or a host
// under load, adds no look and trips nothing. The emulator session's watchdog and the waits of dk-session (which run without a session) share it.

/**
 * Counts consecutive looks at the same progress key. `look(key)` returns the count of the current run of equal keys (0 on a change, and for
 * the first look, which only sets the baseline); `trips(limit)` is the rule. A look that failed or got no answer is not a look.
 */
export class StallCounter {
  #key: string | undefined;
  #stalled = 0;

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

  /** The emulator was idle on purpose (paused with nothing to wait for): the run starts again and the next look is a baseline. */
  idle(): void {
    this.#stalled = 0;
  }
}
