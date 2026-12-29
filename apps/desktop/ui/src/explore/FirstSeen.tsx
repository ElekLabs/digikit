import { Show, type JSX } from 'solid-js';

/** When a change was first seen. */
export default function FirstSeen(props: { ms: number | null }): JSX.Element {
  return (
    <Show when={props.ms !== null}>
      <span class="explore-ms">{props.ms} ms</span>
    </Show>
  );
}
