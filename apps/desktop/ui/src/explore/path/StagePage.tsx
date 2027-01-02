// The page of one box of the signal path: what it is, where the fact comes from, and its load.
import { For, Show, type JSX } from 'solid-js';
import { percent } from '@digi/workbench-core/path/box-costs.ts';
import type { Exploration } from '../exploration';

const proofs = { firmware: 'Read in the firmware.', manual: 'From the manual.', none: 'Not checked.' };

export default function StagePage(props: { exploration: Exploration }): JSX.Element {
  const model = () => props.exploration.path;
  const node = () => {
    const item = props.exploration.item();
    return item?.kind === 'stage' ? model().node(item.id) : undefined;
  };
  const what = () => {
    if (node()!.analog) return 'Analog circuit. No digikit modules here.';
    return node()!.owner === 'modulePlace' ? 'A place for a module.' : 'A step of the Elektron firmware.';
  };
  /** What moves the step in the path. */
  const where = () => {
    const { setBy, orAfter } = node()!;
    const after = orAfter && model().node(orAfter)?.name;
    if (after) return setBy ? `${setBy} can also put it after the ${after}.` : `It can also run after the ${after}.`;
    return setBy && `Moves with ${setBy}.`;
  };
  /** The names of the boxes at the other end of its edges. */
  const ends = (near: 'from' | 'to') => {
    const far = near === 'from' ? 'to' : 'from';
    const all = (model().path()?.lines ?? []).flatMap((line) => line.edges);
    const edges = all.filter((edge) => edge[near] === node()!.id);
    return edges.map((edge) => model().nameOf(edge[far])).join(', ');
  };
  const own = () => {
    const value = model().costs()?.boxes.get(node()!.id);
    return typeof value === 'number' ? percent(value) : undefined;
  };
  const shared = () => (model().costs()?.shared ?? []).filter((sum) => sum.nodes.includes(node()!.id));
  const together = (ids: string[]) =>
    ids
      .filter((id) => id !== node()!.id)
      .map((id) => model().nameOf(id))
      .join(', ');
  /** What to say where the capture has nothing for the step. */
  const none = () => (model().costs() ? 'Not measured on its own.' : 'Not measured');
  return (
    <Show when={node()} fallback={<p class="explore-note">Not in this signal path.</p>}>
      {(shown) => (
        <>
          <h2>{shown().name}</h2>
          <p>{what()}</p>
          <Show when={ends('to')}>
            <p>From: {ends('to')}</p>
          </Show>
          <Show when={ends('from')}>
            <p>To: {ends('from')}</p>
          </Show>
          <Show when={where()}>
            <p>{where()}</p>
          </Show>
          <p>{proofs[shown().proof]}</p>
          <Show when={shown().fn}>
            {(name) => (
              <p>
                Function{' '}
                <Show when={model().functionPage()} fallback={<code>{name()}</code>}>
                  {(item) => (
                    <button type="button" class="explore-link" onClick={() => props.exploration.open(item())}>
                      {name()}
                    </button>
                  )}
                </Show>
              </p>
            )}
          </Show>
          <h3>Load</h3>
          <Show when={own() !== undefined || shared().length > 0} fallback={<p>{none()}</p>}>
            <ul>
              <Show when={own()}>
                <li>{own()} for this step</li>
              </Show>
              <For each={shared()}>
                {(sum) => (
                  <li>
                    {percent(sum.value)} together with {together(sum.nodes)}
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
