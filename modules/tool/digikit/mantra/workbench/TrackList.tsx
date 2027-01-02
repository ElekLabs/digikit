import { Index, Show } from 'solid-js';
import { trackName } from '@digi/module-ui';
import { StatusChip, Switch } from '@digi/module-ui/ui';
import StepCells from './StepCells';
import type { MantraStore, TrackView } from './mantra-store';
import { stripSteps, stripText } from './steps';

/**
 * One row for each voice track: number, switch, generator and the state of its steps.
 * The row's button selects it.
 */
export default function TrackList(props: { store: MantraStore }) {
  // oxlint-disable-next-line solid/reactivity -- the store belongs to the page and does not change while it is open
  const store = props.store;

  /** The generator's label as the row shows it. */
  const label = (view: TrackView) => {
    if (view.gone) return 'Missing generator';
    return store.generator(view.generator)?.label ?? view.generator;
  };

  /** Up and Down move to the neighbouring track. */
  function move(event: KeyboardEvent, track: number) {
    const delta = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (!delta) return;
    const buttons = [...(event.currentTarget as HTMLElement).closest('ul')!.querySelectorAll<HTMLButtonElement>('button.mt-select')];
    const next = buttons[track + delta];
    if (!next) return;
    event.preventDefault();
    next.focus();
    store.select(track + delta);
  }

  return (
    <section class="mt-list" aria-labelledby="mt-tracks-title">
      <h3 class="mt-title" id="mt-tracks-title">
        Tracks
      </h3>
      <ul class="mt-rows">
        <Index each={store.tracks()}>
          {(view) => (
            <li classList={{ sel: store.selected() === view().track, off: !view().on }}>
              <Switch
                aria-label={`${trackName(view().track)} on`}
                checked={view().on}
                onChange={(event) => store.setOn(view().track, event.currentTarget.checked)}
              />
              <button
                type="button"
                class="mt-select"
                aria-pressed={store.selected() === view().track}
                onClick={() => store.select(view().track)}
                onKeyDown={(event) => move(event, view().track)}
              >
                <span class="mt-num">{view().track + 1}</span>
                <span class="mt-gen">{label(view())}</span>
                <Show when={view().on && !view().taken && !view().gone && view().trigs} fallback={<span class="mt-strip-gap" />}>
                  <StepCells
                    steps={stripSteps(view().length)}
                    mask={view().mask}
                    trigs={view().trigs}
                    size="small"
                    label={view().mask ? stripText(view().mask!, view().trigs!, stripSteps(view().length).length) : undefined}
                  />
                </Show>
                <Show when={!view().on}>
                  <StatusChip tone="muted">Off</StatusChip>
                </Show>
                <Show when={view().on && view().taken}>
                  <StatusChip tone="warn">Taken by another module</StatusChip>
                </Show>
                <Show when={view().on && view().gone}>
                  <StatusChip tone="warn">Generator missing</StatusChip>
                </Show>
              </button>
            </li>
          )}
        </Index>
      </ul>
    </section>
  );
}
