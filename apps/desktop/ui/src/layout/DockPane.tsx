// One side of the bottom dock (InstrumentDock.tsx): a slim header with the tabs of the instruments that live on this side and the side's
// buttons, and the active instrument below it.
import { For, Show, type JSX } from 'solid-js';
import type { Available, Instrument, Side } from './dock-layout';

export default function DockPane(props: {
  /** 0: the left side (or the only one); 1: the right side. */
  index: 0 | 1;
  side: Side;
  /** The dock has two sides. */
  split: boolean;
  canSplit: boolean;
  /** The instruments this target and host can show (the analyzer is not on every host). */
  available: Available;
  onPick(instrument: Instrument): void;
  onSplit(): void;
  /** The active tab goes to the other side. */
  onMove(): void;
  /** Split: the split ends. Not split: the dock closes. */
  onClose(): void;
  children: JSX.Element;
}) {
  const move = () => `Move ${props.side.active} to the ${props.index === 0 ? 'right' : 'left'} side`;
  // one element while the dock is split: its label follows the active tab, so it keeps the keyboard focus
  const arrow = () => (
    <Show when={props.split}>
      <button type="button" class="dock-button" data-move title={move()} aria-label={move()} onClick={props.onMove}>
        {props.index === 0 ? '→' : '←'}
      </button>
    </Show>
  );
  const close = () => (props.split ? 'End the split' : 'Close the dock');

  return (
    <section class="dock-pane" aria-label={`Instrument pane ${props.index + 1}`}>
      <header class="dock-pane-head">
        {props.index === 1 && arrow()}
        <div class="dock-picker" role="group" aria-label="Instrument">
          <For each={props.side.tabs.filter((i) => i === props.side.active || props.available(i))}>
            {(instrument) => (
              <button
                type="button"
                class="dock-pick"
                aria-pressed={props.side.active === instrument}
                onClick={() => props.onPick(instrument)}
              >
                {instrument}
              </button>
            )}
          </For>
        </div>
        {props.index === 0 && arrow()}
        <span class="sp" />
        <Show when={props.canSplit}>
          <button type="button" class="dock-button" title="Split the dock into two sides" onClick={props.onSplit}>
            Split
          </button>
        </Show>
        <Show when={!props.split || props.index === 1}>
          <button
            type="button"
            class="dock-button"
            title={close()}
            aria-label={close()}
            data-shortcut={props.split ? undefined : 'instruments'}
            onClick={props.onClose}
          >
            ×
          </button>
        </Show>
      </header>
      <div class="dock-pane-body">{props.children}</div>
    </section>
  );
}
