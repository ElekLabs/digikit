// A list that a module gives in pages, read into one answer, so a page sees one value.
import type { QueryOutcome } from './query-result.ts';

/** One page of a list: its items and the `first` of the next page, 0 when there is none. */
export interface ListPage<T> {
  items: readonly T[];
  next: number;
  /** Changes when the list does. A list without it is taken as it comes. */
  revision?: number;
}

/** How often a list that changed between two pages is read again before the read gives up until its next turn. */
const ATTEMPTS = 3;

/** The whole list that `read` gives page by page, or why there is none; `busy` when it kept changing. */
export async function readPages<T>(
  read: (first: number) => Promise<QueryOutcome<ListPage<T>>>,
): Promise<QueryOutcome<T[]>> {
  for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
    const items: T[] = [];
    let revision: number | undefined;
    let first = 0;
    let moved = false;
    do {
      const out = await read(first);
      if (!out.ok) return out;
      moved = revision !== undefined && out.value.revision !== revision;
      if (moved) break;
      revision = out.value.revision;
      items.push(...out.value.items);
      // a next that does not move on ends the read
      first = out.value.next > first ? out.value.next : 0;
    } while (first);
    if (!moved) return { ok: true, value: items };
  }
  return { ok: false, error: { kind: 'busy' } };
}
