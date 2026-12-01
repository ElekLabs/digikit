// The question the workspace asks in the app's own UI (WorkspaceConfirm.tsx): a promise that settles when the user answers. A new question
// while one waits answers the old one with no.
import { createSignal } from 'solid-js';

export function createWorkspaceConfirm() {
  const [question, setQuestion] = createSignal<{ message: string; answer(ok: boolean): void }>();
  return {
    question,
    ask(message: string): Promise<boolean> {
      question()?.answer(false);
      return new Promise((resolve) => {
        const entry = {
          message,
          answer(ok: boolean) {
            if (question() === entry) setQuestion(undefined);
            resolve(ok);
          },
        };
        setQuestion(entry);
      });
    },
  };
}
