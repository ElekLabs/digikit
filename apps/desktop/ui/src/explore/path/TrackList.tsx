// The tracks of the device, as one listbox: a click or an arrow chooses the track of the picture.
import { For, Show, type JSX } from 'solid-js';
import type { PathExploration } from './path-exploration';

export default function TrackList(props: { path: PathExploration }): JSX.Element {
  let element!: HTMLDivElement;
  function onKeyDown(event: KeyboardEvent) {
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = Math.min(Math.max(props.path.chosen() + step, 0), props.path.tracks().length - 1);
    props.path.choose(next);
    element.querySelectorAll<HTMLElement>('[role="option"]')[next]?.focus();
  }
  return (
    // oxlint-disable-next-line jsx-a11y/interactive-supports-focus -- the keys of the focused option bubble to the list
    <div class="path-tracks" role="listbox" aria-label="Tracks" ref={element} onKeyDown={onKeyDown}>
      <For each={props.path.tracks()}>
        {(track, at) => (
          <button
            type="button"
            role="option"
            aria-selected={at() === props.path.chosen()}
            tabindex={at() === props.path.chosen() ? 0 : -1}
            onClick={() => props.path.choose(at())}
          >
            {track.name}
            <Show when={track.kind === 'analog'}>
              <small>Analog</small>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}
