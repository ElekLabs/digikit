import { createSignal, For, Show } from 'solid-js';

interface Hit {
  url: string;
  title: string;
  header: string | undefined;
  excerpt: string;
}
interface PagefindResult {
  data(): Promise<{ url: string; excerpt: string; meta: { title?: string; header?: string } }>;
}
interface Pagefind {
  options(options: { baseUrl: string }): Promise<void>;
  search(query: string): Promise<{ results: PagefindResult[] }>;
}

/** An excerpt is HTML with the matches in `<mark>`; the list shows its text. */
const plain = (html: string) => new DOMParser().parseFromString(html, 'text/html').body.textContent ?? '';

/** The documentation search box: Pagefind's index, written beside the built pages, is loaded on first use. */
export default function DocsSearch(props: { base: string }) {
  const [hits, setHits] = createSignal<Hit[]>([]);
  const [state, setState] = createSignal<'idle' | 'ready' | 'no-index' | 'error'>('idle');
  let pagefind: Promise<Pagefind> | undefined;
  // The index lists pages by site path; the site may sit under a base path.
  const load = () =>
    (pagefind ??= import(/* @vite-ignore */ `${props.base}pagefind/pagefind.js`).then(async (pf: Pagefind) => {
      await pf.options({ baseUrl: props.base });
      return pf;
    }));

  async function run(query: string) {
    if (query.trim() === '') {
      setHits([]);
      return setState('idle');
    }
    try {
      const found = await (await load()).search(query);
      const top = await Promise.all(found.results.slice(0, 8).map((r) => r.data()));
      setHits(
        top.map((d) => ({
          url: d.url,
          title: d.meta.title ?? d.url,
          header: d.meta.header,
          excerpt: plain(d.excerpt),
        })),
      );
      setState('ready');
    } catch {
      pagefind = undefined;
      // the dev server writes no index; a built site that fails to load or search it is an error
      setState(import.meta.env.DEV ? 'no-index' : 'error');
    }
  }

  return (
    <div class="docs-search">
      <input
        type="search"
        placeholder="Search the documentation"
        aria-label="Search the documentation"
        onInput={(e) => void run(e.currentTarget.value)}
      />
      <p class="docs-search-note" role="status" aria-live="polite">
        {state() === 'no-index'
          ? 'Search needs the built site: the dev server has no search index.'
          : state() === 'error'
            ? 'Search failed to load. Reload the page to try again.'
            : state() === 'ready'
              ? hits().length === 0
                ? 'No results'
                : `${hits().length} ${hits().length === 1 ? 'result' : 'results'}`
              : ''}
      </p>
      <Show when={hits().length > 0}>
        <ul class="docs-hits">
          <For each={hits()}>
            {(hit) => (
              <li>
                <a href={hit.url}>{hit.title}</a>
                <Show when={hit.header}>
                  <code>{hit.header}</code>
                </Show>
                <p>{hit.excerpt}</p>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
