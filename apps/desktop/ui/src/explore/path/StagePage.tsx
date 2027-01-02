// The page of one box of the signal path: what it is, what is not checked, and its load.
import { For, Show, type JSX } from 'solid-js';
import { percent } from '@digi/workbench-core/path/box-costs.ts';
import type { Exploration } from '../exploration';

export default function StagePage(props: { exploration: Exploration }): JSX.Element {
  const model = () => props.exploration.path;
  const node = () => {
    const item = props.exploration.item();
    return item?.kind === 'stage' ? model().node(item.id) : undefined;
  };
  const what = () => {
    if (node()!.analog) return 'Analog circuit. digikit never writes here.';
    return node()!.owner === 'modulePlace' ? 'A place for a module.' : 'A step of the Elektron firmware.';
  };
  const own = () => {
    const value = model().costs()?.boxes.get(node()!.id);
    return typeof value === 'number' ? percent(value) : undefined;
  };
  const shared = () => (model().costs()?.shared ?? []).filter((sum) => sum.nodes.includes(node()!.id));
  return (
    <Show when={node()} fallback={<p class="explore-note">Not in this signal path.</p>}>
      {(shown) => (
        <>
          <h2>{shown().name}</h2>
          <p>{what()}</p>
          <Show when={shown().setBy}>
            <p>Moves with {shown().setBy}.</p>
          </Show>
          <Show when={!shown().checked}>
            <p>Not checked: {shown().open}</p>
          </Show>
          <h3>Load</h3>
          <Show when={own() !== undefined || shared().length > 0} fallback={<p>Not measured</p>}>
            <ul>
              <Show when={own()}>
                <li>{own()} for this step</li>
              </Show>
              <For each={shared()}>
                {(sum) => (
                  <li>
                    {percent(sum.value)} shared by {sum.nodes.map((id) => model().node(id)?.name ?? id).join(', ')}
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </>
      )}
    </Show>
  );
}
