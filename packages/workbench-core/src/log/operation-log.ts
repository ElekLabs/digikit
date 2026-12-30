// The warnings and errors of one operation (a job's run), kept for as long as the operation's result is shown: until it is dismissed or the next
// operation begins. The entries are the log's own (the same objects, the same text); the log's cap and the drawer's Clear do not reach them.
// A page's banner reads this.
import { createSignal } from 'solid-js';
import type { LogEntry } from './log-entry.ts';
import { filterEntries } from './log-filter.ts';
import type { LogStore } from './log-store.ts';

export class OperationLog {
  readonly #op = createSignal<string>();
  readonly #kept = createSignal<LogEntry[]>([]);
  readonly #stop: () => void;

  /** Follows `store` for the entries of `source` that the current operation writes. */
  constructor(store: LogStore, source: string) {
    this.#stop = store.subscribe((added) => {
      const op = this.#op[0]();
      if (op === undefined) return;
      const mine = filterEntries(added, { source, level: 'warn', op });
      if (mine.length) this.#kept[1]((kept) => [...kept, ...mine]);
    });
  }

  /** The operation `op` begins: the previous one's entries are dropped. */
  begin(op: string | number): void {
    this.#kept[1]([]);
    this.#op[1](String(op));
  }

  /** The result is dismissed: nothing is kept until the next `begin`. */
  dismiss(): void {
    this.#op[1](undefined);
    this.#kept[1]([]);
  }

  /** The kept warnings and errors, oldest first (a reactive read). */
  entries = (): LogEntry[] => this.#kept[0]();

  dispose(): void {
    this.#stop();
  }
}
