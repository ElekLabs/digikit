// Answers arrive in any order; only the one to the latest question counts.

export interface Question {
  /** No later question was asked, and none were dropped. */
  isLatest(): boolean;
  /** Takes the answer unless a later question is already answered. */
  accept(): boolean;
}

export class LatestAnswer {
  #asked = 0;
  #answered = 0;

  ask(): Question {
    const ticket = ++this.#asked;
    return {
      isLatest: () => ticket === this.#asked,
      accept: () => {
        if (ticket < this.#answered) return false;
        this.#answered = ticket;
        return true;
      },
    };
  }

  /** The question that is out no longer matters. */
  drop(): void {
    this.#asked++;
  }
}
