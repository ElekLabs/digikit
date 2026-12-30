// A list that shows its first five entries; a click opens the rest.
import { For, Show, type JSX } from 'solid-js';

const SHOWN = 5;

export default function FoldedList<T>(props: { items: readonly T[]; children(item: T): JSX.Element }): JSX.Element {
  const List = (list: { items: readonly T[] }) => (
    <ul class="explore-values">
      <For each={list.items}>{(item) => <li>{props.children(item)}</li>}</For>
    </ul>
  );
  return (
    <>
      <List items={props.items.slice(0, SHOWN)} />
      <Show when={props.items.length > SHOWN}>
        <details class="explore-more">
          <summary>{props.items.length - SHOWN} more</summary>
          <List items={props.items.slice(SHOWN)} />
        </details>
      </Show>
    </>
  );
}
