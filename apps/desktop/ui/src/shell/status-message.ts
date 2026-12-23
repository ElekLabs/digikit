// The status bar's one message: progress, confirmations and the reason a command did not run (no failure). Progress stays until the next message replaces it; a confirmation clears itself
// after a few seconds. A failure has no verb here: it is a notice (notices/notices.ts), because it must stay until the user acts or the cause
// is gone. The clock is passed in, so a test runs the clearing on a fake one.
import { createSignal } from 'solid-js';

/** How long a confirmation stays. */
export const CONFIRMATION_MS = 6000;

export interface StatusClock {
  /** Run `run` once after `ms`; the returned function cancels it. */
  after(ms: number, run: () => void): () => void;
}

export const realClock: StatusClock = {
  after(ms, run) {
    const timer = setTimeout(run, ms);
    return () => clearTimeout(timer);
  },
};

export function createStatusMessage(clock: StatusClock) {
  const [text, setText] = createSignal('');
  let cancelClear: (() => void) | undefined;

  const replace = (next: string) => {
    cancelClear?.();
    cancelClear = undefined;
    setText(next);
  };

  return {
    text,
    /** Work in progress: shown until the next message. */
    progress: replace,
    /** Something done, or why a command did nothing: shown for a few seconds. */
    confirm(next: string): void {
      replace(next);
      if (next) cancelClear = clock.after(CONFIRMATION_MS, () => replace(''));
    },
    clear: () => replace(''),
    /** The owner goes: no timer outlives it. */
    dispose(): void {
      cancelClear?.();
      cancelClear = undefined;
    },
  };
}

export type StatusMessage = ReturnType<typeof createStatusMessage>;
