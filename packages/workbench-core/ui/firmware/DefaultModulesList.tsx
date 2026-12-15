// The rows of the default modules of one device: a tick per entry and a note. The Default modules drop-down (DefaultModules.tsx) shows it.
import { For, Show, type JSX } from 'solid-js';
import { useFirmwareApp } from '../../src/transfer/app-context.ts';
import './default-modules.css';

export default function DefaultModulesList(props: { device: string; note: string }): JSX.Element {
  const { defaults } = useFirmwareApp();
  const { entriesFor, setTick, unticked } = defaults;
  const entries = () => entriesFor(props.device);
  return (
    <>
      <For each={entries()} fallback={<p class="defmods-note">This device has no default modules.</p>}>
        {(e) => (
          <label class="defmods-row">
            <input
              type="checkbox"
              checked={!(unticked()[props.device] ?? []).includes(e.id)}
              onChange={(ev) => setTick(props.device, e.id, ev.currentTarget.checked)}
            />
            <span class="defmods-id">{e.id}</span>
            <span class="defmods-sum">{e.summary}</span>
          </label>
        )}
      </For>
      <Show when={entries().length > 0}>
        <p class="defmods-note">{props.note}</p>
      </Show>
    </>
  );
}
