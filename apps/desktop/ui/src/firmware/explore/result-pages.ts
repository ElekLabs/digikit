// The pages of one question's list, asked for as their rows are wanted. A page of another revision means
// that a database was replaced: then every page is dropped and asked for again.
import type { FirmwarePage, FirmwareRow } from '@digi/workbench-core/host/firmware-index.ts';

export const PAGE_ROWS = 100;

export class ResultPages {
  readonly #ask: (offset: number, limit: number) => Promise<FirmwarePage>;
  readonly #changed: () => void;
  #head: FirmwarePage | undefined;
  #rows = new Map<number, FirmwareRow[]>();
  #asked = new Map<number, Promise<void>>();
  /** Counts the restarts: an answer to a question from before one is dropped. */
  #revisions = 0;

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

  /** Asks for the pages of the rows from `from` up to `to` that were not asked for yet. */
  load(from: number, to: number): Promise<unknown> {
    const wanted: Promise<void>[] = [];
    for (let page = Math.floor(from / PAGE_ROWS); page <= Math.floor(Math.max(from, to - 1) / PAGE_ROWS); page++) {
      let asked = this.#asked.get(page);
      if (!asked) {
        asked = this.#fetch(page);
        this.#asked.set(page, asked);
      }
      wanted.push(asked);
    }
    return Promise.all(wanted);
  }

  /** A page that failed stays asked for, so that it is not asked in a loop. */
  async #fetch(page: number): Promise<void> {
    const revisions = this.#revisions;
    const found = await this.#ask(page * PAGE_ROWS, PAGE_ROWS);
    if (revisions !== this.#revisions) return;
    if (this.#head && this.#head.revision !== found.revision) {
      this.#revisions++;
      this.#rows.clear();
      this.#asked = new Map([[page, Promise.resolve()]]);
    }
    this.#head = found;
    this.#rows.set(page, found.rows);
    this.#changed();
  }
}
