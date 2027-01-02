import { Button } from '@digi/module-ui/ui';
import { For } from 'solid-js';
import AskFirst, { type Asking } from './AskFirst';
import { EXAMPLES } from './examples';

/** A button for each example. It asks before it replaces a changed text. */
export default function ExampleChoice(props: { asking: Asking; changed: boolean; onChoose: (text: string) => void }) {
  const choose = (text: string, from: HTMLElement) => {
    if (!props.changed) {
      props.asking.drop();
      return props.onChoose(text);
    }
    props.asking.ask({ at: 'example', text: 'Replace your script?', action: 'Replace', run: () => props.onChoose(text) }, from);
  };
  return (
    <div class="mt-examples" role="group" aria-label="Example">
      <span class="mt-label">Example:</span>
      <For each={EXAMPLES}>{(example) => <Button onClick={(event) => choose(example.text, event.currentTarget)}>{example.name}</Button>}</For>
      <AskFirst asking={props.asking} at="example" />
    </div>
  );
}
