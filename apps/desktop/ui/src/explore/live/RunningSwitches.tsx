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
        title="Measure the code that runs on the target. Click again to stop."
        onClick={() => props.running.toggle()}
      >
        Running now
      </button>
      <Show when={props.running.on()}>
        <button
          type="button"
          class="explore-chip"
          aria-pressed={props.running.cost()}
          title="Show the share of each function"
          onClick={() => props.running.toggleCost()}
        >
          Cost
        </button>
      </Show>
    </Show>
  );
}
