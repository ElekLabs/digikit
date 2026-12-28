// What a function was seen to respond to: the parameters it works state out from, then those that change its signal.
import { For, Show, type JSX } from 'solid-js';
import type { FirmwareResponse } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';
import FirstSeen from './FirstSeen';

/** The signal parameters shown before the rest is folded away. */
const SHOWN = 5;

export default function Responses(props: {
  responses: FirmwareResponse[];
  note: string | null;
  open(item: ExploreItem): void;
}): JSX.Element {
  const of = (how: FirmwareResponse['how']) => props.responses.filter((response) => response.how === how);
  const List = (list: { items: FirmwareResponse[] }) => (
    <ul class="explore-values">
      <For each={list.items}>
        {(response) => (
          <li>
            <button
              type="button"
              class="explore-link"
              onClick={() => props.open({ kind: 'parameter', id: response.id })}
            >
              {response.page} · {response.name}
            </button>{' '}
            <FirstSeen ms={response.firstMs} />
          </li>
        )}
      </For>
    </ul>
  );
  return (
    <>
      <Show when={!props.responses.length}>
        <span class="explore-muted">{props.note ?? 'nothing observed'}</span>
      </Show>
      <List items={of('derives')} />
      <Show when={of('signal').length}>
        <p class="explore-subhead">changes the signal of</p>
        <List items={of('signal').slice(0, SHOWN)} />
        <Show when={of('signal').length > SHOWN}>
          <details class="explore-more">
            <summary>{of('signal').length - SHOWN} more</summary>
            <List items={of('signal').slice(SHOWN)} />
          </details>
        </Show>
      </Show>
    </>
  );
}
