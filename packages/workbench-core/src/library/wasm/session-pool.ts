// Up to `max` started sessions, each with one piece of work at a time. Work over the maximum waits, first come first served. One free session is kept for
// later work; another that becomes free with nothing waiting is ended.
import { unlessAborted } from '../../unless-aborted.ts';

export interface PooledSession {
  /** Ends the session; its work in progress fails with `why`. */
  end(why: unknown): void;
}

interface Waiter {
  grant(): void;
  refuse(why: Error): void;
}

const closedError = () => new Error('The module compiler was closed');

export class SessionPool<S extends PooledSession> {
  readonly #max: number;
  readonly #start: (onEnded: (session: S) => void) => Promise<S>;
  readonly #live = new Set<S>();
  readonly #starting = new Set<Promise<S>>();
  readonly #waiting = new Set<Waiter>();
  #idle: S[] = [];
  #taken = 0;
  #closes = 0;

  constructor(max: number, start: (onEnded: (session: S) => void) => Promise<S>) {
    this.#max = max;
    this.#start = start;
  }

  /** Runs `work` on a session. An abort rejects with its reason; it ends the session when `work` runs on it. */
  async run<R>(work: (session: S) => Promise<R>, signal?: AbortSignal): Promise<R> {
    await this.#enter(signal);
    const taking = this.#take();
    let session: S;
    try {
      session = await unlessAborted(taking, signal);
      signal?.throwIfAborted();
    } catch (e) {
      // the place stays taken until the start ends: never more sessions than the maximum
      void taking
        .then(
          (s) => this.#keep(s),
          () => {},
        )
        .finally(() => this.#leave());
      throw e;
    }
    const abort = () => session.end(signal!.reason);
    signal?.addEventListener('abort', abort, { once: true });
    try {
      return await work(session);
    } finally {
      signal?.removeEventListener('abort', abort);
      this.#keep(session);
      this.#leave();
    }
  }

  /** Ends every session and refuses the waiting work. */
  async close(): Promise<void> {
    const why = closedError();
    this.#closes++;
    for (const waiter of this.#waiting) waiter.refuse(why);
    this.#waiting.clear();
    for (const session of this.#live) session.end(why);
    await Promise.allSettled(this.#starting);
  }

  async #enter(signal?: AbortSignal): Promise<void> {
    signal?.throwIfAborted();
    if (this.#taken < this.#max) {
      this.#taken++;
      return;
    }
    await new Promise<void>((resolve, reject) => {
      const abort = () => {
        this.#waiting.delete(waiter);
        reject(signal!.reason);
      };
      const waiter: Waiter = {
        grant: () => {
          signal?.removeEventListener('abort', abort);
          resolve();
        },
        refuse: (why) => {
          signal?.removeEventListener('abort', abort);
          reject(why);
        },
      };
      this.#waiting.add(waiter);
      signal?.addEventListener('abort', abort, { once: true });
    });
  }

  /** Gives the place to the next waiting work, or frees it. */
  #leave(): void {
    const [next] = this.#waiting;
    if (!next) {
      this.#taken--;
      return;
    }
    this.#waiting.delete(next);
    next.grant();
  }

  async #take(): Promise<S> {
    const idle = this.#idle.pop();
    if (idle) return idle;
    const closes = this.#closes;
    const starting = this.#start((ended) => this.#forget(ended)).then((session) => {
      if (closes !== this.#closes) {
        const why = closedError();
        session.end(why);
        throw why;
      }
      this.#live.add(session);
      return session;
    });
    this.#starting.add(starting);
    try {
      return await starting;
    } finally {
      this.#starting.delete(starting);
    }
  }

  #keep(session: S): void {
    if (!this.#live.has(session)) return;
    if (this.#waiting.size === 0 && this.#idle.length > 0) session.end(new Error('The module compiler was not needed'));
    else this.#idle.push(session);
  }

  #forget(session: S): void {
    this.#live.delete(session);
    this.#idle = this.#idle.filter((s) => s !== session);
  }
}
