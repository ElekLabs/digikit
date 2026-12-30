import { Button } from '@digi/module-ui/ui';
import { For, Show, createSignal } from 'solid-js';
import { EXAMPLES } from './examples';

/** A button for each example. It asks before it replaces a text that is not an example. */
export default function ExampleChoice(props: { text: () => string; onChoose: (text: string) => void }) {
  const [asked, setAsked] = createSignal<string>();
  let opener: HTMLButtonElement | undefined;
  // the question's buttons go away, so the focus goes back first
  const close = () => {
    opener?.focus();
    setAsked(undefined);
  };
  const replace = (text: string) => {
    close();
    props.onChoose(text);
  };
  const choose = (text: string, from: HTMLButtonElement) => {
    opener = from;
    if (EXAMPLES.some((example) => example.text === props.text())) replace(text);
    else setAsked(text);
  };
  return (
    <div class="mt-examples" role="group" aria-label="Example">
      <span class="mt-label">Example:</span>
      <For each={EXAMPLES}>{(example) => <Button onClick={(event) => choose(example.text, event.currentTarget)}>{example.name}</Button>}</For>
      <Show when={asked()}>
        {(text) => (
          <span class="mt-examples" role="alert">
            Replace your script?
            <Button variant="danger" onClick={() => replace(text())}>
              Replace
            </Button>
            <Button onClick={close}>Cancel</Button>
          </span>
        )}
      </Show>
    </div>
  );
}
