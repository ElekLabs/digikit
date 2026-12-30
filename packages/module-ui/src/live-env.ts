/** The time live reading waits on and measures with. The app passes the wall clock; a test moves its own by hand. */
export interface LiveClock {
  now(): number;
  /** Runs `run` after `ms`; the returned function cancels it. */
  after(ms: number, run: () => void): () => void;
}

/** Whether the window is shown: nothing is asked while it is not. */
export interface LiveVisibility {
  visible(): boolean;
  /** `changed` runs when the window is shown, hidden or given the focus, until the returned function is called. */
  subscribe(changed: () => void): () => void;
}

export interface LiveEnv {
  clock: LiveClock;
  visibility: LiveVisibility;
}

/** The clock and the window of the browser the app or a sandboxed page runs in. Outside a browser the window counts as shown. */
export function browserLiveEnv(): LiveEnv {
  return {
    clock: {
      now: () => Date.now(),
      after(ms, run) {
        const handle = setTimeout(run, ms);
        return () => clearTimeout(handle);
      },
    },
    visibility: {
      visible: () => (globalThis as { document?: Document }).document?.visibilityState !== 'hidden',
      subscribe(changed) {
        if (typeof document === 'undefined' || typeof window === 'undefined') return () => {};
        document.addEventListener('visibilitychange', changed);
        window.addEventListener('focus', changed);
        return () => {
          document.removeEventListener('visibilitychange', changed);
          window.removeEventListener('focus', changed);
        };
      },
    },
  };
}
