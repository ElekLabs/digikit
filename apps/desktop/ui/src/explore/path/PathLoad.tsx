// The load above the picture, and where the numbers are from.
import { For, Show, type JSX } from 'solid-js';
import { percent } from '@digi/workbench-core/path/box-costs.ts';
import UsageBar from '@digi/workbench-core/ui/components/UsageBar.tsx';
import type { PathExploration } from './path-exploration';

const clock = (at: number) => new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });

const part = (key: string, size: number, name: string) => {
  const legend = `${name} ${percent(size)}`;
  return { key, size, title: legend, legend };
};

export default function PathLoad(props: { path: PathExploration }): JSX.Element {
  const names = (ids: string[]) => ids.map((id) => props.path.node(id)?.name ?? id).join(', ');
  const analog = () => props.path.tracks()[props.path.chosen()]?.kind === 'analog';
  return (
    <div class="path-load">
      <Show when={props.path.costs()}>
        {(costs) => (
          <UsageBar
            parts={[part('boxes', costs().inBoxes, 'In a box'), part('others', costs().notInBoxes, 'Not in a box')]}
            base={100}
            label="DSP load"
          />
        )}
      </Show>
      <p>
        <strong>
          Total load:{' '}
          {props.path.costs()?.ofBlock
            ? percent(props.path.costs()!.inBoxes + props.path.costs()!.notInBoxes)
            : 'not measured'}
        </strong>
        <Show when={!props.path.takenAt()}>
          <span>Record a profile to see the load.</span>
        </Show>
        <Show when={props.path.costs()?.ofBlock === false}>
          <span>Share of the measured load</span>
        </Show>
        <Show when={props.path.takenAt()}>{(at) => <span>From capture, {clock(at())}</span>}</Show>
        <Show when={analog()}>
          <span>Analog: digikit never writes here</span>
        </Show>
      </p>
      <Show when={props.path.failure()}>{(why) => <p role="alert">{why()}</p>}</Show>
      <For each={props.path.costs()?.shared}>
        {(sum) => (
          <p class="path-shared">
            <strong>{percent(sum.value)}</strong> shared by {names(sum.nodes)}
          </p>
        )}
      </For>
    </div>
  );
}
