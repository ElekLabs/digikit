// The pages of one question's list, asked for as their rows are wanted: one request at a time, and after
// it only what is wanted by then. A page of another revision means that a database was replaced: then
// every page is dropped and asked for again.
import type { FirmwarePage, FirmwareRow } from '@digi/workbench-core/host/firmware-index.ts';

export const PAGE_ROWS = 100;

export class ResultPages {
  readonly #ask: (offset: number, limit: number) => Promise<FirmwarePage>;
  readonly #changed: () => void;
  #head: FirmwarePage | undefined;
  #rows = new Map<number, FirmwareRow[]>();
  /** The pages of the rows that were wanted last. */
  #wanted: number[] = [];
  /** A page that failed is not asked again while it stays wanted, so that it is not asked in a loop. */
  #failed = new Set<number>();
  #running: Promise<void> | undefined;

  constructor(ask: (offset: number, limit: number) => Promise<FirmwarePage>, changed: () => void = () => {}) {
    this.#ask = ask;
    this.#changed = changed;
  }

  /** The newest page: what it says of the whole list holds. None before the first answer. */
  head(): FirmwarePage | undefined {
    return this.#head;
  }

  row(index: number): FirmwareRow | undefined {
    return this.#rows.get(Math.floor(index / PAGE_ROWS))?.[index % PAGE_ROWS];
  }

  /**
   * Asks for the pages of the rows from `from` up to `to` that did not come yet. Fulfilled when what is
   * wanted by then has come.
   */
  load(from: number, to: number): Promise<void> {
    const first = Math.floor(from / PAGE_ROWS);
    const last = Math.floor(Math.max(from, to - 1) / PAGE_ROWS);
    this.#wanted = Array.from({ length: last - first + 1 }, (_, i) => first + i);
    for (const page of this.#failed) if (!this.#wanted.includes(page)) this.#failed.delete(page);
    return this.#running ?? this.#start();
  }

  #next(): number | undefined {
    return this.#wanted.find((page) => !this.#rows.has(page) && !this.#failed.has(page));
  }

  #start(): Promise<void> {
    if (this.#next() === undefined) return Promise.resolve();
    // cleared by #run itself, which has a first await before it can end
    this.#running = this.#run();
    return this.#running;
  }

  async #run(): Promise<void> {
    try {
      for (let page = this.#next(); page !== undefined; page = this.#next()) await this.#fetch(page);
    } finally {
      this.#running = undefined;
    }
  }

  async #fetch(page: number): Promise<void> {
    let found: FirmwarePage;
    try {
      found = await this.#ask(page * PAGE_ROWS, PAGE_ROWS);
    } catch (error) {
      this.#failed.add(page);
      throw error;
    }
    if (this.#head && this.#head.revision !== found.revision) this.#rows.clear();
    this.#head = found;
    this.#rows.set(page, found.rows);
    this.#changed();
  }
}
