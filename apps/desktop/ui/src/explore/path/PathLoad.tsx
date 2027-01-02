// The line above the picture.
import { For, Show, type JSX } from 'solid-js';
import type { PathExploration } from './path-exploration';

export default function PathLoad(props: { path: PathExploration }): JSX.Element {
  const line = () => props.path.load();
  return (
    <div class="path-load">
      <p>
        <Show when={line().total}>{(text) => <strong>{text()}</strong>}</Show>
        <For each={line().facts}>{(fact) => <span>{fact}</span>}</For>
      </p>
      <Show when={props.path.failure()}>{(why) => <p role="alert">{why()}</p>}</Show>
    </div>
  );
}
