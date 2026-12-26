import { createEffect, createSignal, on, onCleanup } from 'solid-js';
import { useQuery, type Live, type QueryOutcome } from '@digi/module-ui';

/** One read page of a paged query: its reply, or why there is none. */
export interface Page<T> {
  reply?: T;
  failure?: string;
  retry(): void;
}

/**
 * The pages asked for so far, each a live query of its own: the device keeps one page of a project it reads from its card, so each page
 * waits for its own answer. `keys` names the pages (a first slot, a start, a cursor); the reads are made in the caller's owner, one for
 * each key, with `usePage`.
 */
export function createPages<T>() {
  const [pages, setPages] = createSignal<ReadonlyMap<number, Page<T>>>(new Map());
  return {
    get: (key: number) => pages().get(key),
    /** Reads the page of `key` while the caller's owner lives. */
    usePage(key: number, read: () => Promise<QueryOutcome<T>>, failureText: (result: QueryOutcome<T>) => string) {
      const query: Live<QueryOutcome<T>> = useQuery(read);
      createEffect(
        on(query, (result) => {
          if (!result) return;
          const page: Page<T> = result.ok
            ? { reply: result.value, retry: query.refresh }
            : { failure: failureText(result), retry: query.refresh };
          setPages((now) => new Map(now).set(key, page));
        }),
      );
      onCleanup(() => setPages((now) => new Map([...now].filter(([other]) => other !== key))));
    },
  };
}
