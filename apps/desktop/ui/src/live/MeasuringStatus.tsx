// The status bar's sign that the target runs with instruments on it, on every page, and the way to take them off.
// Both are `LiveRun`'s state and its `stop`: nothing is kept here.
import { Show, createSignal, onCleanup, untrack, type JSX } from 'solid-js';
import { isMeasuring, type LiveRun } from '@digi/workbench-core/live/live-run.ts';

export default function MeasuringStatus(props: { run: LiveRun }): JSX.Element {
  const run = untrack(() => props.run);
  const [state, setState] = createSignal(run.state());
  onCleanup(run.subscribe(setState));
  return (
    <Show when={isMeasuring(state()) || state().name === 'stopping'}>
      <span class="measuring" title="What runs on the target is measured: it runs slower.">
        Measuring
        <button
          type="button"
          class="measuring-stop"
          aria-label="Stop measuring"
          disabled={state().name === 'stopping'}
          onClick={() => void props.run.stop()}
        >
          Stop
        </button>
      </span>
    </Show>
  );
}
