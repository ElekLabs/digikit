import type { QueryOutcome } from '@digi/module-ui';
import type { Clock } from './clock';

/** What a waiting request gets when the queue closes before it ran. */
const CLOSED: QueryOutcome<never> = { ok: false, error: { kind: 'unavailable' } };

/** A request goes first when its priority is higher; equal ones keep their order. */
export const PRIORITY = { edit: 3, read: 2, preview: 1, poll: 0 } as const;

interface Job {
  key: string | undefined;
  priority: number;
  run: () => Promise<QueryOutcome<unknown>>;
  waiters: ((outcome: QueryOutcome<unknown>) => void)[];
  tries: number;
}

/**
 * The one line of requests to the device: one at a time, never overlapping. A waiting request with the same `key` is replaced by the newer
 * (its waiters all get the answer of the newer one), so a drag queues one write and not fifty. A `busy` answer is asked again after
 * `retryMs`, up to `maxTries` times, with the queue held meanwhile.
 */
export class RequestQueue {
  readonly #clock: Clock;
  readonly #retryMs: number;
  readonly #maxTries: number;
  readonly #waiting: Job[] = [];
  #running = false;
  #closed = false;
  #cancelRetry: (() => void) | undefined;

  constructor(clock: Clock, options: { retryMs?: number; maxTries?: number } = {}) {
    this.#clock = clock;
    this.#retryMs = options.retryMs ?? 200;
    this.#maxTries = options.maxTries ?? 25;
  }

  /** Queues `run`; resolves with the device's answer, or `unavailable` when the queue closed first. */
  submit<T>(priority: number, key: string | undefined, run: () => Promise<QueryOutcome<T>>): Promise<QueryOutcome<T>> {
    if (this.#closed) return Promise.resolve(CLOSED);
    return new Promise((resolve) => {
      const waiter = resolve as (outcome: QueryOutcome<unknown>) => void;
      const same = key === undefined ? undefined : this.#waiting.find((job) => job.key === key);
      if (same) {
        same.run = run;
        same.priority = Math.max(same.priority, priority);
        same.waiters.push(waiter);
      } else {
        this.#waiting.push({ key, priority, run, waiters: [waiter], tries: 0 });
      }
      this.#pump();
    });
  }

  /** Drops what waits and answers it `unavailable`; the request in flight finishes and is answered as the device did. */
  close() {
    this.#closed = true;
    this.#cancelRetry?.();
    this.#cancelRetry = undefined;
    for (const job of this.#waiting.splice(0)) for (const waiter of job.waiters) waiter(CLOSED);
  }

  #next(): Job | undefined {
    let best = -1;
    this.#waiting.forEach((job, index) => {
      if (best < 0 || job.priority > this.#waiting[best]!.priority) best = index;
    });
    return best < 0 ? undefined : this.#waiting.splice(best, 1)[0];
  }

  #pump() {
    if (this.#running || this.#cancelRetry || this.#closed) return;
    const job = this.#next();
    if (!job) return;
    this.#running = true;
    void this.#start(job);
  }

  async #start(job: Job) {
    let outcome: QueryOutcome<unknown>;
    try {
      outcome = await job.run();
    } catch {
      outcome = { ok: false, error: { kind: 'unavailable' } };
    }
    this.#running = false;
    if (!outcome.ok && outcome.error.kind === 'busy' && ++job.tries < this.#maxTries && !this.#closed) {
      // back in the line (a newer request with its key replaces it), after a pause in which nothing else is asked
      this.#waiting.push(job);
      this.#cancelRetry = this.#clock.after(this.#retryMs, () => {
        this.#cancelRetry = undefined;
        this.#pump();
      });
      return;
    }
    for (const waiter of job.waiters) waiter(outcome);
    this.#pump();
  }
}
