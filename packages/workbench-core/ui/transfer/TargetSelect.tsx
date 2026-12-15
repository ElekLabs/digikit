// The target selector: the emulator (where the app has one), or a MIDI port with a device on it (env.ts). Used in the Transfer and Firmware pages
// of the site, and once in the desktop app's title bar (TitleBar.tsx), which every page shares. The list of ports is read when the page opens and with the rescan button (a page with its own Refresh passes `reload`: the
// list is read again when that number changes, and the button is left out); the port in use stays in the list.
import { For, Show, type JSX } from 'solid-js';
import { createPortList } from './port-list.ts';
import { errorLine } from '../../src/modules/backend.ts';
import { useTransferApp } from '../../src/transfer/app-context.ts';
import { targetLabel } from '../../src/transfer/target.ts';
import {
  targetChoices,
  targetFromValue,
  targetValue,
  VALUE_EMULATOR,
  VALUE_NONE,
} from '../../src/transfer/target-choices.ts';
import './target-select.css';

export default function TargetSelect(props: {
  disabled?: boolean;
  onError?: (m: string) => void;
  reload?: () => number;
}): JSX.Element {
  const app = useTransferApp();
  const { selectTarget, target } = app.target;
  const { ports, rescanButton } = createPortList({ onError: props.onError, reload: props.reload });
  const options = () =>
    targetChoices({ emulator: !!app.env.targets.emulator, ports: ports(), current: target() }).ports;
  const selectValue = () => targetValue(target());
  const pick = async (value: string) => {
    try {
      await selectTarget(targetFromValue(value));
    } catch (e) {
      props.onError?.(errorLine(e));
    }
  };
  return (
    <span class="target-select">
      <label>
        <span class="dim">Target</span>{' '}
        <select
          aria-label="Target"
          disabled={props.disabled}
          value={selectValue()}
          onChange={(e) => void pick(e.currentTarget.value)}
        >
          <Show when={target().kind === 'none'}>
            <option value={VALUE_NONE}>{options().length ? 'Pick a MIDI port' : 'No MIDI port found'}</option>
          </Show>
          <Show when={app.env.targets.emulator}>
            <option value={VALUE_EMULATOR}>Emulator</option>
          </Show>
          <For each={options()}>
            {(name) => <option value={name}>{targetLabel({ kind: 'midi', port: name })}</option>}
          </For>
        </select>
      </label>
      <Show when={!props.reload}>
        <button
          type="button"
          class="act small"
          disabled={props.disabled}
          title="Look for MIDI ports again"
          onClick={() => void rescanButton()}
        >
          Rescan
        </button>
      </Show>
      <Show when={app.env.targets.emulator && target().kind === 'midi'}>
        <span class="dim">a real device</span>
      </Show>
    </span>
  );
}
