// The line above the picture: what the numbers on the boxes are, and where they are from.
import { Show, type JSX } from 'solid-js';
import { percent } from '@digi/workbench-core/path/box-costs.ts';
import type { PathExploration } from './path-exploration';

const clock = (at: number) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });

export default function PathLoad(props: { path: PathExploration }): JSX.Element {
  /** With a calibration the whole load is known; else the numbers are shares of what was measured. */
  const whole = () => {
    const costs = props.path.costs();
    if (!costs) return;
    return costs.ofBlock ? `Total load: ${percent(costs.inBoxes + costs.notInBoxes)}.` : 'Share of the measured load.';
  };
  return (
    <div class="path-load">
      <p>
        <Show
          when={props.path.takenAt()}
          fallback={
            <>
              <strong>Total load: not measured.</strong>
              <span>Record a profile to see the load.</span>
            </>
          }
        >
          {(at) => (
            <>
              <Show when={whole()}>{(text) => <strong>{text()}</strong>}</Show>
              <span>From capture, {clock(at())}.</span>
              <Show when={props.path.costs()}>
                {(costs) => <span>{Math.round(costs().notInBoxes)} % elsewhere</span>}
              </Show>
            </>
          )}
        </Show>
      </p>
      <Show when={props.path.failure()}>{(why) => <p role="alert">{why()}</p>}</Show>
    </div>
  );
}
