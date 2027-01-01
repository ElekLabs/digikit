/** The one question of the Script tab: it asks before something is lost. */
import { Button } from '@digi/module-ui/ui';
import { Show, createEffect, onCleanup } from 'solid-js';
import { cell } from '../cell';

interface Question {
  /** the place that shows it */
  at: string;
  text: string;
  /** the label of the button that goes on */
  action: string;
  run: () => void;
}

export class Asking {
  readonly #question = cell<(Question & { opener: HTMLElement }) | undefined>(undefined);

  /** The question to show at `at`. */
  question(at: string) {
    const question = this.#question.get();
    return question?.at === at ? question : undefined;
  }

  /** Replaces a question that waits. */
  ask(question: Question, opener: HTMLElement) {
    this.#question.set({ ...question, opener });
  }

  /** What it asked about is no longer what the user does. */
  drop() {
    this.#question.set(undefined);
  }

  answer(yes: boolean) {
    const question = this.#question.get();
    if (!question) return;
    // the question's buttons go away, so the focus goes back first
    question.opener.focus();
    this.#question.set(undefined);
    if (yes) question.run();
  }
}

export default function AskFirst(props: { asking: Asking; at: string }) {
  // Escape answers Cancel, from anywhere: the focus stays on the button that asked
  createEffect(() => {
    if (!props.asking.question(props.at)) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') props.asking.answer(false);
    };
    document.addEventListener('keydown', escape);
    onCleanup(() => document.removeEventListener('keydown', escape));
  });
  return (
    <Show when={props.asking.question(props.at)}>
      {(question) => (
        <span class="mt-ask" role="alert">
          {question().text}
          <Button variant="danger" onClick={() => props.asking.answer(true)}>
            {question().action}
          </Button>
          <Button onClick={() => props.asking.answer(false)}>Cancel</Button>
        </span>
      )}
    </Show>
  );
}
