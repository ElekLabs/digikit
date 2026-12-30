// The ReturnPoint owns where the person came from when they followed a link to another page: the page, the named
// place, the scroll positions around the link and the link itself. A place names itself with `data-place`.
// It is empty or holds one origin: `follow` replaces what it holds and `back` uses it up. An origin belongs to a
// subject (the target and its start); once that is another, what was there is gone and so is the origin.
import { createSignal } from 'solid-js';

export interface ReturnDeps<Page> {
  page(): Page;
  setPage(page: Page): void;
  /** What the pages show. Reactive; another value empties the point. */
  subject(): unknown;
  /** Runs when the page that was set is on screen. */
  frame?(run: () => void): void;
}

interface Origin<Page> {
  page: Page;
  place: HTMLElement;
  link: HTMLElement;
  subject: unknown;
  scrolls: [Element, top: number, left: number][];
}

export type ReturnPoint = ReturnType<typeof createReturnPoint>;

function originOf<Page>(link: HTMLElement, page: Page, subject: unknown): Origin<Page> | undefined {
  const place = link.closest<HTMLElement>('[data-place]');
  if (!place) return;
  const scrolls: Origin<Page>['scrolls'] = [];
  for (let element = link.parentElement; element; element = element.parentElement)
    if (element.scrollTop || element.scrollLeft) scrolls.push([element, element.scrollTop, element.scrollLeft]);
  return { page, place, link, subject, scrolls };
}

function restore<Page>({ place, link, scrolls }: Origin<Page>) {
  for (const [element, top, left] of scrolls) {
    element.scrollTop = top;
    element.scrollLeft = left;
  }
  // a list that was read again has a new element for the same link
  const key = link.dataset.link;
  const again = link.isConnected
    ? link
    : key === undefined
      ? undefined
      : place.querySelector<HTMLElement>(`[data-link="${key}"]`);
  again?.focus({ preventScroll: true });
}

export function createReturnPoint<Page>(deps: ReturnDeps<Page>) {
  const frame = deps.frame ?? ((run: () => void) => requestAnimationFrame(run));
  const [origin, setOrigin] = createSignal<Origin<Page>>();
  const held = () => {
    const kept = origin();
    return kept && kept.subject === deps.subject() ? kept : undefined;
  };

  return {
    /** The name of the place to go back to, or none. */
    label: () => held()?.place.dataset.place,
    /** `link` leads to `destination`. A link on that page itself, or outside a named place, leaves no way back. */
    follow(link: HTMLElement | undefined, destination: Page) {
      const page = deps.page();
      setOrigin(() => (link && page !== destination ? originOf(link, page, deps.subject()) : undefined));
    },
    back() {
      const kept = held();
      setOrigin(undefined);
      if (!kept) return;
      deps.setPage(kept.page);
      frame(() => restore(kept));
    },
  };
}
