import { createSignal, For, Show } from 'solid-js';

interface Hit {
  url: string;
  title: string;
  excerpt: string;
}
interface PagefindResult {
  data(): Promise<{ url: string; excerpt: string; meta: { title?: string } }>;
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
  const [state, setState] = createSignal<'idle' | 'ready' | 'unavailable'>('idle');
  let pagefind: Promise<Pagefind> | undefined;
  // The index lists pages by site path; the site may sit under a base path.
  const load = () =>
    (pagefind ??= import(/* @vite-ignore */ `${props.base}pagefind/pagefind.js`).then(async (pf: Pagefind) => {
      await pf.options({ baseUrl: props.base });
      return pf;
    }));

  async function run(query: string) {
    if (query.trim() === '') return setHits([]);
    try {
      const found = await (await load()).search(query);
      const top = await Promise.all(found.results.slice(0, 8).map((r) => r.data()));
      setHits(top.map((d) => ({ url: d.url, title: d.meta.title ?? d.url, excerpt: plain(d.excerpt) })));
      setState('ready');
    } catch {
      pagefind = undefined;
      setState('unavailable');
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
      <Show when={state() === 'unavailable'}>
        <p class="docs-search-note">Search needs the built site (it has no index in the dev server).</p>
      </Show>
      <Show when={hits().length > 0}>
        <ul class="docs-hits">
          <For each={hits()}>
            {(hit) => (
              <li>
                <a href={hit.url}>{hit.title}</a>
                <p>{hit.excerpt}</p>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}
