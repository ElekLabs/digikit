// The page of one step of the signal path.
import { For, Show, type JSX } from 'solid-js';
import type { Exploration } from '../exploration';

export default function StagePage(props: { exploration: Exploration }): JSX.Element {
  const model = () => props.exploration.path;
  const page = () => {
    const item = props.exploration.item();
    return item?.kind === 'stage' ? model().step(item.id) : undefined;
  };
  return (
    <Show when={page()}>
      {(shown) => (
        <>
          <h2>{shown().name}</h2>
          <For each={shown().facts}>{(fact) => <p>{fact}</p>}</For>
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
          <Show when={shown().load.length > 0} fallback={<p>{shown().noLoad}</p>}>
            <ul>
              <For each={shown().load}>{(sum) => <li>{sum}</li>}</For>
            </ul>
          </Show>
        </>
      )}
    </Show>
  );
}
