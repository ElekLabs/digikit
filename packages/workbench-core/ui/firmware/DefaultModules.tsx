// The Default modules drop-down: the run-time modules that are installed and enabled together with the firmware (the desktop app: the edition's list). The same control stands in the Firmware pane and next to the emulator's firmware file. The user can
// untick an entry; the choice is kept per device (default-modules-state.ts). Renders nothing where the app gives no default modules (the site).
import { Show, createMemo, createSignal, createUniqueId, type JSX } from 'solid-js';
import { defaultsLabel } from '../../src/firmware/default-modules-core.ts';
import { useFirmwareApp } from '../../src/transfer/app-context.ts';
import Popover from '../menu/Popover.tsx';
import DefaultModulesList from './DefaultModulesList.tsx';
import './default-modules.css';

export interface DefaultModulesProps {
  /** The device id the list is for; undefined until it is known. */
  device: string | undefined;
  /** Why the control is off (shown as its title), or empty. */
  off?: string;
  /** What the note under the list says. */
  note: string;
}

export default function DefaultModules(props: DefaultModulesProps): JSX.Element {
  const { env, defaults } = useFirmwareApp();
  const { tickedFor } = defaults;
  const [open, setOpen] = createSignal(false);
  const popoverId = `defmods-${createUniqueId()}`;
  let button: HTMLButtonElement | undefined;
  // The rows depend only on the device id: a parent that re-sends the same id must not rebuild them (a click would land on a removed row).
  const dev = createMemo(() => props.device);
  const ticked = () => {
    const d = dev();
    return d ? tickedFor(d).length : 0;
  };
  const off = () =>
    props.off || (props.device ? '' : 'Choose the firmware file first. The list depends on the device.');
  return (
    <Show when={env.defaultModules}>
      <span class="defmods">
        <button
          type="button"
          ref={(el) => {
            button = el;
            el.setAttribute('popovertarget', popoverId);
            el.setAttribute('popovertargetaction', 'toggle');
          }}
          class="defmods-btn"
          classList={{ on: open() }}
          aria-haspopup="true"
          aria-expanded={open()}
          disabled={!!off()}
          title={off() || 'Modules installed and enabled with the firmware.'}
        >
          {defaultsLabel(ticked())} <span aria-hidden="true">▾</span>
        </button>
        <Popover
          id={popoverId}
          open={open()}
          anchor={button}
          class="defmods-pop"
          label="Default modules"
          onOpenChange={setOpen}
        >
          <Show when={open() && dev()}>{(device) => <DefaultModulesList device={device()} note={props.note} />}</Show>
        </Popover>
      </span>
    </Show>
  );
}
