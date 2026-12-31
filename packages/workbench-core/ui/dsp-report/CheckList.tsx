import { For, Show } from 'solid-js';
import StatusBadge from './StatusBadge.tsx';
import type { Outcome } from './result.ts';

/** Outcomes that are of no knob, folded under their count. */
export default function CheckList(props: { title: string; rows: Outcome[] }) {
  return (
    <Show when={props.rows.length}>
      <details>
        <summary>
          {props.title} ({props.rows.length})
        </summary>
        <ul class="dr-checks">
          <For each={props.rows}>
            {(outcome) => (
              <li>
                <StatusBadge status={outcome.status} />
                <span>{outcome.check}</span>
                <span>{outcome.value}</span>
                <small>{outcome.detail}</small>
              </li>
            )}
          </For>
        </ul>
      </details>
    </Show>
  );
}
