// The sources of sound of the device, tracks and inputs, as one listbox: a click or an arrow chooses whose
// picture is shown.
import { For, Show, type JSX } from 'solid-js';
import type { PathExploration } from './path-exploration';

export default function SourceList(props: { path: PathExploration }): JSX.Element {
  let element!: HTMLDivElement;
  function onKeyDown(event: KeyboardEvent) {
    const last = props.path.sources().length - 1;
    const chosen = props.path.chosen();
    const to = { ArrowDown: chosen + 1, ArrowUp: chosen - 1, Home: 0, End: last }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    const next = Math.min(Math.max(to, 0), last);
    props.path.choose(next);
    element.querySelectorAll<HTMLElement>('[role="option"]')[next]?.focus();
  }
  return (
    // oxlint-disable-next-line jsx-a11y/interactive-supports-focus -- the keys of the focused option bubble to the list
    <div class="path-sources" role="listbox" aria-label="Tracks and inputs" ref={element} onKeyDown={onKeyDown}>
      <For each={props.path.sources()}>
        {(source, at) => (
          <button
            type="button"
            role="option"
            classList={{ input: !source.kind }}
            aria-selected={at() === props.path.chosen()}
            tabindex={at() === props.path.chosen() ? 0 : -1}
            onClick={() => props.path.choose(at())}
          >
            {source.name}
            <Show when={source.kind === 'analog'}>
              <small>Analog</small>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}
