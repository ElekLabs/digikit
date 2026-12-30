import type { LiveClock, LiveEnv } from './live-env.ts';
import type { ModuleChannel } from './module-channel.ts';
import { sameValue } from './same-value.ts';

/** Reads share this many milliseconds a turn: one read of an open page every `TURN_MS`, round robin over its reads. */
export const TURN_MS = 250;
/** A reply that says `loading` is asked again after this until the device has finished. */
export const LOADING_MS = 200;
/** A read the device had to load (from its card) is asked again only this often, and when the window gets the focus. */
export const LOADED_MS = 5000;

export interface LiveOptions {
  /** A faster rate than the shared turn, for a value that moves while it is watched (a playhead). */
  everyMs?: number;
  /** True while the value must not be replaced (the user is editing it): it is not asked, and the new value comes after. */
  paused?: () => boolean;
}

/** One kept read. */
export interface LiveHandle {
  /** Asks again at once. */
  refresh(): void;
  /** Forgets the value (the read now asks for something else) and asks at once. */
  restart(): void;
  stop(): void;
}

export interface LiveListener<T> {
  value(value: T): void;
  /** True while the device does not answer: the value stays the last one. */
  lost?(lost: boolean): void;
}

interface Entry {
  read: () => Promise<unknown>;
  listener: LiveListener<unknown>;
  options: LiveOptions;
  due: number;
  /** The value last handed on, boxed: a read may answer `undefined`. */
  last?: { value: unknown };
  /** The device had to load this: it is asked slowly once it has answered. */
  loads: boolean;
  /** Moves when the value in flight no longer counts. */
  epoch: number;
}

/**
 * The reads of one open page: each is asked at once, then again while the window is shown, and handed on only when its answer differs.
 * One read is in flight at a time. No module says that something changed: asking again is what finds it. A closed page has no reads, and
 * asks nothing. The host says through the channel when to stop (an upload, a flash) and when the module set changed.
 */
export class LiveQueries {
  readonly #clock: LiveClock;
  readonly #env: LiveEnv;
  readonly #channel: Pick<ModuleChannel, 'subscribe'> | undefined;
  readonly #entries = new Set<Entry>();
  #asking: Entry | undefined;
  #cancel: (() => void) | undefined;
  #release: (() => void) | undefined;
  #hostPaused = false;
  /** The long reads of the page that run or wait. */
  #long = 0;
  #lastLong: Promise<unknown> = Promise.resolve();
  #changes: number | undefined;

  constructor(env: LiveEnv, channel?: Pick<ModuleChannel, 'subscribe'>) {
    this.#env = env;
    this.#clock = env.clock;
    this.#channel = channel;
  }

  add<T>(read: () => Promise<T>, listener: LiveListener<T>, options: LiveOptions = {}): LiveHandle {
    const entry: Entry = {
      read,
      listener,
      options,
      due: this.#clock.now(),
      loads: false,
      epoch: 0,
    };
    if (this.#entries.size === 0) this.#open();
    this.#entries.add(entry);
    this.#plan();
    return {
      refresh: () => {
        entry.last = undefined;
        this.#now([entry]);
      },
      restart: () => {
        entry.last = undefined;
        entry.loads = false;
        this.#now([entry]);
      },
      stop: () => {
        if (!this.#entries.delete(entry)) return;
        if (this.#entries.size === 0) this.#close();
        else this.#plan();
      },
    };
  }

  /**
   * Runs a long read of the page's own (many requests, such as a whole file). No repeated read is asked while it runs: the device may
   * keep only one thing it loaded from its card, and a read of another one would drop what this one is reading. Long reads run one at
   * a time.
   */
  during<T>(read: () => Promise<T>): Promise<T> {
    this.#long++;
    this.#plan();
    const result = this.#lastLong.then(read).finally(() => {
      this.#long--;
      this.#plan();
    });
    this.#lastLong = result.catch(() => {});
    return result;
  }

  /** The page wrote something: every read is asked again at once, and an answer already on its way is dropped. */
  wrote() {
    // a read that can be held for an edit hands its answer on again: what it shows may be the draft, not the last answer
    for (const entry of this.#entries) if (entry.options.paused) entry.last = undefined;
    this.#now(this.#entries);
  }

  #now(entries: Iterable<Entry>) {
    const now = this.#clock.now();
    for (const entry of entries) {
      entry.due = now;
      entry.epoch++;
    }
    this.#plan();
  }

  #open() {
    const stopVisibility = this.#env.visibility.subscribe(() => {
      if (this.#env.visibility.visible()) this.#now(this.#entries);
      else this.#plan();
    });
    const stopChannel = this.#channel?.subscribe((event) => {
      if (event.kind !== 'live') return;
      const changed = this.#changes !== undefined && this.#changes !== event.changes;
      this.#changes = event.changes;
      const resumed = this.#hostPaused && !event.paused;
      this.#hostPaused = event.paused;
      // an upload may have changed the card, which the slow reads would see only seconds later
      if (changed || resumed) this.#now(this.#entries);
      else this.#plan();
    });
    this.#release = () => {
      stopVisibility();
      stopChannel?.();
    };
  }

  #close() {
    this.#cancel?.();
    this.#cancel = undefined;
    this.#release?.();
    this.#release = undefined;
    this.#hostPaused = false;
    this.#changes = undefined;
  }

  /** Sets the one timer: for the read that is due first, unless one is in flight or nothing may be asked. */
  #plan() {
    this.#cancel?.();
    this.#cancel = undefined;
    if (this.#asking || this.#hostPaused || this.#long > 0 || !this.#env.visibility.visible()) return;
    let next: Entry | undefined;
    for (const entry of this.#entries) if (!next || entry.due < next.due) next = entry;
    if (!next) return;
    const run = () => {
      this.#cancel = undefined;
      void this.#ask(next);
    };
    const wait = next.due - this.#clock.now();
    if (wait > 0) {
      this.#cancel = this.#clock.after(wait, run);
      return;
    }
    // due now: after the caller's own turn, with no timer to wait on
    let cancelled = false;
    this.#cancel = () => void (cancelled = true);
    queueMicrotask(() => {
      if (!cancelled) run();
    });
  }

  async #ask(entry: Entry) {
    if (entry.options.paused?.()) {
      entry.due = this.#clock.now() + this.#interval(entry);
      return this.#plan();
    }
    this.#asking = entry;
    const epoch = entry.epoch;
    let answer: { value: unknown } | undefined;
    try {
      answer = { value: await entry.read() };
    } catch {
      /* lost: nothing changes */
    }
    this.#asking = undefined;
    // stopped, overtaken by a write or taken up by the user while it was out: this answer counts for nothing
    if (this.#entries.has(entry) && entry.epoch === epoch && !entry.options.paused?.()) this.#take(entry, answer);
    this.#plan();
  }

  #take(entry: Entry, answer: { value: unknown } | undefined) {
    const now = this.#clock.now();
    const lost = !answer || isLost(answer.value);
    entry.listener.lost?.(lost);
    if (lost) {
      entry.due = now + this.#interval(entry);
      // before there is a value, the page shows why there is none
      if (answer && !entry.last) {
        entry.last = answer;
        entry.listener.value(answer.value);
      }
      return;
    }
    const value = answer.value;
    if (isLoading(value)) {
      entry.loads = true;
      entry.due = now + LOADING_MS;
      // a finished value stays while the device loads it again
      if (entry.last && !isLoading(entry.last.value) && !isLost(entry.last.value)) return;
    } else {
      entry.due = now + (entry.loads ? LOADED_MS : this.#interval(entry));
    }
    if (entry.last && sameValue(entry.last.value, value)) return;
    entry.last = { value };
    entry.listener.value(value);
  }

  #interval(entry: Entry): number {
    if (entry.options.everyMs !== undefined) return entry.options.everyMs;
    let shared = 0;
    for (const other of this.#entries) if (other.options.everyMs === undefined && !other.loads) shared++;
    return TURN_MS * Math.max(1, shared);
  }
}

/** A query or setting result that says the request did not get through: the device is busy, silent or out of reach. */
function isLost(value: unknown): boolean {
  const failed = value as { ok?: unknown; error?: { kind?: string; code?: unknown } } | null;
  if (failed?.ok !== false) return false;
  const why = failed.error?.kind ?? failed.error?.code;
  return why === 'timeout' || why === 'busy' || why === 'unavailable';
}

/** A query reply with `loading` set: the device reads its card for it. */
function isLoading(value: unknown): boolean {
  return (value as { value?: { loading?: unknown } } | null)?.value?.loading === true;
}
