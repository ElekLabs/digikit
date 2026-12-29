// Who has the emulator's one `cf.profile` of the main processor inside the app. A live measurement borrows it; a recording of the Profile pane
// takes it back first, because each of the two clears the counters.

export class ProfilerLoan {
  #giveBack: (() => Promise<void>) | undefined;

  /** The borrower says how to take the profiler back from it; the answer ends the loan. */
  lend(giveBack: () => Promise<void>): () => void {
    this.#giveBack = giveBack;
    return () => {
      if (this.#giveBack === giveBack) this.#giveBack = undefined;
    };
  }

  /** Resolves when nobody borrows the profiler. */
  async reclaim(): Promise<void> {
    const giveBack = this.#giveBack;
    this.#giveBack = undefined;
    await giveBack?.();
  }
}
