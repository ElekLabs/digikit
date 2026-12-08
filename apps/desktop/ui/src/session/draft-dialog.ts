// The New Workspace dialog as the answer of an inquiry: it is open while the question is pending, and closed when the question is answered (the
// dialog's Create, or its dismissal as `null`) or cancelled (the run's abort). It holds nothing else, so there is no flag to keep in step.
import { createSignal } from 'solid-js';
import type { Draft } from './command';

export function createDraftDialog() {
  /** The pending question's way to answer. */
  const [pending, setPending] = createSignal<(draft: Draft | null) => void>();

  return {
    /** The dialog is open: the question is pending. */
    open: () => pending() !== undefined,
    /** The inquiry: resolves with the dialog's result, or `null` when `signal` aborts first. */
    ask(signal: AbortSignal): Promise<Draft | null> {
      return new Promise<Draft | null>((resolve) => {
        const answer = (draft: Draft | null) => {
          signal.removeEventListener('abort', cancel);
          setPending(undefined);
          resolve(draft);
        };
        const cancel = () => answer(null);
        if (signal.aborted) return cancel();
        signal.addEventListener('abort', cancel, { once: true });
        setPending(() => answer);
      });
    },
    /** The dialog's answer (`null`: dismissed). Nothing when no question is pending. */
    answer: (draft: Draft | null) => pending()?.(draft),
  };
}

export type DraftDialog = ReturnType<typeof createDraftDialog>;
