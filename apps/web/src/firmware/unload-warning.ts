// The site's adapter of "may the app close now?" (workbench-core jobs/close-guard.ts): while a job warns, leaving the page asks first. The browser
// shows its own text.

export function createUnloadWarning(page: Pick<Window, 'addEventListener' | 'removeEventListener'>) {
  const ask = (event: BeforeUnloadEvent): void => {
    event.preventDefault();
    // Chrome before 119 asks only for a set returnValue
    event.returnValue = true;
  };
  return {
    /** Ask before the page is left, or no longer; safe to repeat (the browser holds one listener of a function). */
    set(warn: boolean): void {
      if (warn) page.addEventListener('beforeunload', ask);
      else page.removeEventListener('beforeunload', ask);
    },
  };
}
