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
  /**
   * Why each page that failed did. It is not asked again while it stays wanted, so that it is not asked in
   * a loop: only when it is wanted anew, or with `retry`.
   */
  #failed = new Map<number, unknown>();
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

  /** Why rows that are wanted did not come; undefined when none of them failed. */
  failure(): unknown {
    const page = this.#wanted.find((wanted) => this.#failed.has(wanted));
    return page === undefined ? undefined : this.#failed.get(page);
  }

  /** Asks again for what failed. */
  retry(): Promise<void> {
    this.#failed.clear();
    this.#changed();
    return this.#running ?? this.#start();
  }

  /**
   * Asks for the pages of the rows from `from` up to `to` that did not come yet. Fulfilled when what is
   * wanted by then has come, and rejected when a page of it failed.
   */
  load(from: number, to: number): Promise<void> {
    const first = Math.floor(from / PAGE_ROWS);
    const last = Math.floor(Math.max(from, to - 1) / PAGE_ROWS);
    this.#wanted = Array.from({ length: last - first + 1 }, (_, i) => first + i);
    let forgotten = false;
    for (const page of this.#failed.keys()) {
      if (!this.#wanted.includes(page)) forgotten = this.#failed.delete(page);
    }
    if (forgotten) this.#changed();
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

  /** A page that fails leaves the others wanted: they are asked for before the failure is reported. */
  async #run(): Promise<void> {
    let failed: { error: unknown } | undefined;
    for (let page = this.#next(); page !== undefined; page = this.#next()) {
      try {
        await this.#fetch(page);
      } catch (error) {
        this.#failed.set(page, error);
        this.#changed();
        failed ??= { error };
      }
    }
    this.#running = undefined;
    if (failed) throw failed.error;
  }

  async #fetch(page: number): Promise<void> {
    const found = await this.#ask(page * PAGE_ROWS, PAGE_ROWS);
    if (this.#head && this.#head.revision !== found.revision) this.#rows.clear();
    this.#head = found;
    this.#rows.set(page, found.rows);
    this.#changed();
  }
}
