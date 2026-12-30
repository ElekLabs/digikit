// Wall seconds per training step: reported as each ends (so the log has them) and kept for the record.
export class PhaseClock {
  #now;
  #report;
  #start;
  #last;
  #seconds = {};

  /** @param {{ now: () => number, report: (line: string) => void }} options  `now`: monotonic seconds; nothing is read before `begin` */
  constructor({ now, report }) {
    this.#now = now;
    this.#report = report;
  }

  begin() {
    this.#start = this.#last = this.#now();
    return this;
  }

  done(name) {
    const at = this.#now();
    this.#seconds[name] = Math.round((at - this.#last) * 100) / 100;
    this.#last = at;
    this.#report(`phase ${name}: ${this.#seconds[name]} s`);
  }

  get seconds() {
    return { ...this.#seconds };
  }

  total() {
    return Math.round((this.#now() - this.#start) * 10) / 10;
  }
}
