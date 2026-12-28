// The question the workspace asks in the app's own UI (WorkspaceConfirm.tsx): a promise that settles when the user answers. A new question
// while one waits is answered with Cancel.
import { createSignal } from 'solid-js';

/** One button of a question; Cancel is always there as well. */
export interface Choice<T> {
  label: string;
  value: T;
  /** Shown as a destructive action. */
  danger?: boolean;
}

interface Question {
  message: string;
  choices: Choice<unknown>[];
  /** The label of the Cancel button when it says what staying keeps; it is then the default button. */
  stay?: string;
  /** Answer with the value of a button, or Cancel. */
  answer(...given: [] | [unknown]): void;
}

export function createWorkspaceConfirm() {
  const [question, setQuestion] = createSignal<Question>();
  /** Ask `message` with `choices`; Cancel, shown as `stay` (or a newer question, or `signal` aborting) answers `cancel`. */
  function choose<T>(
    message: string,
    choices: Choice<T>[],
    cancel: T,
    signal?: AbortSignal,
    stay?: string,
  ): Promise<T> {
    question()?.answer();
    return new Promise((resolve) => {
      const entry: Question = {
        message,
        choices,
        stay,
        answer(...given) {
          signal?.removeEventListener('abort', cancelled);
          if (question() === entry) setQuestion(undefined);
          resolve(given.length > 0 ? (given[0] as T) : cancel);
        },
      };
      const cancelled = () => entry.answer();
      if (signal?.aborted) return resolve(cancel);
      signal?.addEventListener('abort', cancelled, { once: true });
      setQuestion(entry);
    });
  }
  return {
    question,
    choose,
    /** One action or Cancel. */
    ask: (message: string, action: string, signal?: AbortSignal, stay?: string): Promise<boolean> =>
      choose(message, [{ label: action, value: true, danger: true }], false, signal, stay),
  };
}
