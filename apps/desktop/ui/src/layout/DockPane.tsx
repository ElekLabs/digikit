// One pane of the bottom dock (Dock.tsx): a slim header with the instrument picker (Scope, Spectrum, Performance, Log) and the pane's own
// buttons, and the instrument below it.
import { For, Show, type JSX } from 'solid-js';
import { INSTRUMENTS, type Instrument } from './dock-layout';

export default function DockPane(props: {
  index: number;
  instrument: Instrument;
  /** The instruments this target and host can show (the analyzer is not on every host). */
  available(instrument: Instrument): boolean;
  canSplit: boolean;
  onPick(instrument: Instrument): void;
  onSplit(): void;
  onClose(): void;
  children: JSX.Element;
}) {
  return (
    <section class="dock-pane" aria-label={`Instrument pane ${props.index + 1}`}>
      <header class="dock-pane-head">
        <div class="dock-picker" role="group" aria-label="Instrument">
          <For each={INSTRUMENTS.filter((i) => i === props.instrument || props.available(i))}>
            {(instrument) => (
              <button
                type="button"
                class="dock-pick"
                aria-pressed={props.instrument === instrument}
                onClick={() => props.onPick(instrument)}
              >
                {instrument}
              </button>
            )}
          </For>
        </div>
        <span class="sp" />
        <Show when={props.canSplit}>
          <button type="button" class="dock-button" title="Split the dock into two panes" onClick={props.onSplit}>
            Split
          </button>
        </Show>
        <button
          type="button"
          class="dock-button"
          title={props.canSplit ? 'Close the dock' : 'Close this pane'}
          aria-label={props.canSplit ? 'Close the dock' : 'Close this pane'}
          data-shortcut={props.canSplit ? 'instruments' : undefined}
          onClick={props.onClose}
        >
          ×
        </button>
      </header>
      <div class="dock-pane-body">{props.children}</div>
    </section>
  );
}
