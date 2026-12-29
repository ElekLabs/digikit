// The MIDI Controller instrument of the dock: channel, input and the last message on top, eight knobs and eight pads below. It draws the
// owners of midi-instrument.ts and passes events on. Every way a pad is let go ends its note: pointer up, cancel or leaving, the key up, focus or
// window lost, and the panel closing.
import { For, Show, createSignal, onCleanup, onMount, untrack } from 'solid-js';
import AddressEditor from './AddressEditor';
import Knob from './Knob';
import { FIRST_KEY, PADS } from './midi-controller';
import { noteName } from './note-name';
import type { MidiInstrument } from './midi-instrument';
import { KNOBS, addressLabel } from './midi-settings';
import type { InputState } from './midi-input';
import './midi-panel.css';

const range = (length: number) => Array.from({ length }, (_, i) => i);
const PANEL = '';

function inputNote(state: InputState): { tone: string; text: string } | undefined {
  switch (state.kind) {
    case 'panel':
      return undefined;
    case 'listening':
      return { tone: 'ok', text: 'Forwarding' };
    case 'waiting':
      return { tone: '', text: 'Waits for the target' };
    case 'missing':
      return { tone: 'warn', text: 'Port is gone. It is used again when it comes back.' };
    case 'refused':
      return { tone: 'warn', text: state.reason };
    case 'failed':
      return { tone: 'bad', text: `Port failed: ${state.reason}` };
  }
}

export default function MidiPanel(props: { panel: MidiInstrument }) {
  // the owners are one object for the panel's whole life
  const { settings, controller, input, off, player, last, error, device } = untrack(() => props.panel);
  const [editing, setEditing] = createSignal<{ knob: number; anchor: HTMLElement }>();
  const disabled = () => !!off();
  const chosen = () => settings.value().input;
  /** The listed ports, and the chosen one while it is gone: the choice stays visible. */
  const options = () => {
    const name = chosen();
    return name === undefined || input.ports().includes(name) ? input.ports() : [...input.ports(), name];
  };

  onMount(() => {
    onCleanup(input.watch());
    window.addEventListener('blur', controller.releaseAll);
    onCleanup(() => {
      window.removeEventListener('blur', controller.releaseAll);
      controller.releaseAll();
    });
  });

  return (
    <section class="midi-panel" aria-label="MIDI Controller">
      <header class="midi-bar">
        <Show when={player()}>
          {(name) => (
            <span class="midi-player" title={name()}>
              <span class="caption">To</span>
              <b>{name()}</b>
            </span>
          )}
        </Show>
        <label>
          <span>Channel</span>
          <select
            value={String(settings.value().channel)}
            onChange={(e) => settings.setChannel(Number(e.currentTarget.value))}
          >
            <For each={range(16)}>
              {(i) => (
                <option value={String(i + 1)} selected={settings.value().channel === i + 1}>
                  {i + 1}
                </option>
              )}
            </For>
          </select>
        </label>
        <label>
          <span>Input</span>
          <select
            class="midi-input-select"
            onChange={(e) => settings.setInput(e.currentTarget.value === PANEL ? undefined : e.currentTarget.value)}
          >
            <option value={PANEL} selected={chosen() === undefined}>
              This panel
            </option>
            <For each={options()}>
              {(port) => (
                <option value={port} selected={chosen() === port} disabled={!!input.refusal(port)}>
                  {input.refusal(port) ? `${port} (the target)` : port}
                </option>
              )}
            </For>
          </select>
        </label>
        <Show when={inputNote(input.state())}>
          {(note) => (
            <span class={`midi-input-note ${note().tone}`} role="status" title={note().text}>
              {note().text}
            </span>
          )}
        </Show>
        <output class="midi-last" aria-label="Last message">
          <span class="caption">Last</span>
          <Show when={last()} fallback={<span class="none">no message yet</span>}>
            {(message) => (
              <>
                <b>{message().kind}</b>
                <Show when={message().number}>
                  <span>{message().number}</span>
                </Show>
                <Show when={message().value !== undefined}>
                  <span>
                    <i>value</i> {message().value}
                  </span>
                </Show>
                <Show when={message().channel !== undefined}>
                  <span>
                    <i>ch</i> {message().channel}
                  </span>
                </Show>
              </>
            )}
          </Show>
        </output>
      </header>
      <Show when={off() || error()}>
        <p class="midi-notice" classList={{ bad: !off() }} role="status">
          {off() || `Send failed: ${error()}`}
          <Show when={device.owes()}>
            <button type="button" class="btn sm" disabled={device.checking()} onClick={() => void device.check()}>
              Check device
            </button>
            <Show when={device.unanswered()}>{(why) => <span>{why()}</span>}</Show>
          </Show>
        </p>
      </Show>
      <div class="midi-surface" classList={{ off: disabled() }}>
        <div class="midi-knobs">
          <For each={range(KNOBS)}>
            {(i) => (
              <Knob
                label={`Knob ${i + 1}`}
                address={addressLabel(settings.value().knobs[i]!)}
                value={controller.value(i)}
                disabled={disabled()}
                onTurn={(value) => controller.turn(i, value)}
                onEnter={(value) => controller.enter(i, value)}
                onEdit={(anchor) => setEditing({ knob: i, anchor })}
              />
            )}
          </For>
        </div>
        <div class="midi-pads" role="group" aria-label="Pads">
          <For each={range(PADS)}>
            {(i) => (
              <button
                type="button"
                class="midi-pad"
                classList={{ held: controller.held(i) }}
                aria-pressed={controller.held(i)}
                aria-label={`Pad ${i + 1}, note ${noteName(FIRST_KEY + i)}`}
                title={`Note ${FIRST_KEY + i}`}
                disabled={disabled()}
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  // a touch captures its target: without the capture it can leave the pad
                  if (e.currentTarget.hasPointerCapture(e.pointerId))
                    e.currentTarget.releasePointerCapture(e.pointerId);
                  controller.press(i);
                }}
                onPointerUp={() => controller.release(i)}
                onPointerLeave={() => controller.release(i)}
                onPointerCancel={() => controller.release(i)}
                onBlur={() => controller.release(i)}
                onKeyDown={(e) => {
                  if (e.key !== ' ' && e.key !== 'Enter') return;
                  e.preventDefault();
                  e.stopPropagation();
                  if (!e.repeat) controller.press(i);
                }}
                onKeyUp={(e) => {
                  if (e.key === ' ' || e.key === 'Enter') controller.release(i);
                }}
              >
                {noteName(FIRST_KEY + i)}
              </button>
            )}
          </For>
        </div>
      </div>
      <AddressEditor
        editing={editing() && { ...editing()!, address: settings.value().knobs[editing()!.knob]! }}
        onChange={(knob, address) => settings.setKnob(knob, address)}
        onClose={() => setEditing(undefined)}
      />
    </section>
  );
}
