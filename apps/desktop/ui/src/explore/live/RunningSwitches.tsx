// The switches of the live measurement: it runs only while the first is on, and the cost, which slows the
// target more, only while the second is.
import { Show, type JSX } from 'solid-js';
import type { Running } from './running';

export default function RunningSwitches(props: { running: Running }): JSX.Element {
  return (
    <Show when={props.running.available}>
      <button
        type="button"
        class="explore-chip"
        aria-pressed={props.running.on()}
        title="Measure the code that runs on the target"
        onClick={() => props.running.toggle()}
      >
        Running now
      </button>
      <Show when={props.running.on()}>
        <button
          type="button"
          class="explore-chip"
          aria-pressed={props.running.cost()}
          title="Sample instructions per function (slower target)"
          onClick={() => props.running.toggleCost()}
        >
          Instruction share
        </button>
      </Show>
    </Show>
  );
}
