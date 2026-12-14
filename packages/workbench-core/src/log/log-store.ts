// The workbench log: one stream of entries that every writer (the desktop app, the site, a page's job) appends to and every reader (the Log
// drawer, a page's banner) queries or follows. The app builds one and hands it to both sides; no module keeps one.
import { batch, createSignal, untrack } from 'solid-js';
import type { LogEntry, LogFilter, LogInput } from './log-entry.ts';
import { filterEntries } from './log-filter.ts';
import { addEntries, clearEntries, emptyLog, unseenErrors } from './log-state.ts';

export class LogStore {
  readonly #state = createSignal(emptyLog());
  readonly #listeners = new Set<(added: LogEntry[]) => void>();
  readonly #now: () => number;

  constructor(now: () => number = Date.now) {
    this.#now = now;
  }

  /** The entries, oldest first; reading it in an effect or a memo follows the log. */
  entries = (): LogEntry[] => this.#state[0]().entries;

  /** The entries a filter shows (a reactive read, as `entries`). */
  query(filter: LogFilter): LogEntry[] {
    return filterEntries(this.entries(), filter);
  }

  /** The id of the newest entry, 0 for none; ids only grow, also after a clear. */
  lastId = (): number => this.#state[0]().nextId - 1;

  /** How many errors came after the entry `seenId`. */
  unseenErrors(seenId: number): number {
    return unseenErrors(this.entries(), seenId);
  }

  write(input: LogInput): void {
    this.writeMany([input]);
  }

  writeMany(inputs: LogInput[]): void {
    if (inputs.length === 0) return;
    const before = untrack(this.#state[0]).nextId;
    batch(() => this.#state[1]((current) => addEntries(current, inputs, this.#now())));
    const added = untrack(this.#state[0]).entries.filter((e) => e.id >= before);
    for (const listener of this.#listeners) listener(added);
  }

  clear(): void {
    this.#state[1](clearEntries);
  }

  /** Call `listener` with the entries of each write, as they were stored; returns the function that stops it. */
  subscribe(listener: (added: LogEntry[]) => void): () => void {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  }
}
