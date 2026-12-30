import { Button } from '@digi/module-ui/ui';
import { For, Show, createSignal } from 'solid-js';
import { EXAMPLES } from './examples';

/** A button for each example. It asks before it replaces a text that is not an example. */
export default function ExampleChoice(props: { text: () => string; onChoose: (text: string) => void }) {
  const [asked, setAsked] = createSignal<string>();
  const replace = (text: string) => {
    setAsked(undefined);
    props.onChoose(text);
  };
  const choose = (text: string) => {
    if (EXAMPLES.some((example) => example.text === props.text())) replace(text);
    else setAsked(text);
  };
  return (
    <div class="mt-examples" role="group" aria-label="Example">
      <span class="mt-label">Example:</span>
      <For each={EXAMPLES}>{(example) => <Button onClick={() => choose(example.text)}>{example.name}</Button>}</For>
      <Show when={asked()}>
        {(text) => (
          <span class="mt-examples" role="alert">
            Replace your script?
            <Button variant="danger" onClick={() => replace(text())}>
              Replace
            </Button>
            <Button onClick={() => setAsked(undefined)}>Cancel</Button>
          </span>
        )}
      </Show>
    </div>
  );
}
