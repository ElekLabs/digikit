// Where the person came from when they followed an address, so that Back puts them there: the page, the scroll
// positions around the link and the link itself. A place names itself with `data-place`.
import { createSignal } from 'solid-js';

export interface ReturnDeps<Page> {
  page(): Page;
  setPage(page: Page): void;
  /** Runs when the page that was set is on screen. */
  frame?(run: () => void): void;
}

export type ReturnPoint = ReturnType<typeof createReturnPoint>;

export function createReturnPoint<Page>(deps: ReturnDeps<Page>) {
  const frame = deps.frame ?? ((run: () => void) => requestAnimationFrame(run));
  const [label, setLabel] = createSignal<string>();
  let restore: (() => void) | undefined;

  function forget() {
    restore = undefined;
    setLabel(undefined);
  }

  return {
    /** The name of the place to go back to, or none. */
    label,
    forget,
    /** `from` is the link that is being followed. */
    remember(from: HTMLElement) {
      const place = from.closest<HTMLElement>('[data-place]');
      if (!place) return forget();
      const page = deps.page();
      const scrolls: [Element, number, number][] = [];
      for (let element = from.parentElement; element; element = element.parentElement)
        if (element.scrollTop || element.scrollLeft) scrolls.push([element, element.scrollTop, element.scrollLeft]);
      const link = from.dataset.link;
      restore = () => {
        deps.setPage(page);
        frame(() => {
          for (const [element, top, left] of scrolls) {
            element.scrollTop = top;
            element.scrollLeft = left;
          }
          // a list that was read again has a new element for the same link
          const again = from.isConnected
            ? from
            : link === undefined
              ? undefined
              : place.querySelector<HTMLElement>(`[data-link="${link}"]`);
          again?.focus({ preventScroll: true });
        });
      };
      setLabel(place.dataset.place);
    },
    back() {
      const go = restore;
      forget();
      go?.();
    },
  };
}
