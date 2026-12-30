// The page's leaving, as the app object's `onPageLeave` effect (env.ts): core state registers here and never reaches for `window`.

export interface PageLeaveListener {
  /** The page is left (`pagehide`). */
  left?(): void;
  /** While registered, leaving the page asks first (`beforeunload`); the browser shows its own text. */
  asks?: true;
}
/** Register; the answer takes the registration back. */
export type OnPageLeave = (listener: PageLeaveListener) => () => void;

type Page = Pick<Window, 'addEventListener' | 'removeEventListener'>;

/** Over the browser's page; where there is none (a run in node) nothing is registered. */
export function createPageLeave(page: () => Page | undefined = () => globalThis.window): OnPageLeave {
  return ({ left, asks }) => {
    const host = page();
    const ask = (event: BeforeUnloadEvent): void => {
      event.preventDefault();
      // Chrome before 119 asks only for a set returnValue
      event.returnValue = true;
    };
    if (left) host?.addEventListener('pagehide', left);
    if (asks) host?.addEventListener('beforeunload', ask);
    return () => {
      if (left) host?.removeEventListener('pagehide', left);
      if (asks) host?.removeEventListener('beforeunload', ask);
    };
  };
}
