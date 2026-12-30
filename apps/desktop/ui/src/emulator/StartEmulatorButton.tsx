// Start Emulator on the blank display of a stopped, selected emulator: the command of the Target menu, with its enable rule.
import { Show, type JSX } from 'solid-js';
import { labelOf } from '../commands/command-table';
import type { CommandRouter } from '../commands/command-router';
import type { Lifecycle } from '../session/target/target';
import { isStopped } from '../target/target-menu-items';

export default function StartEmulatorButton(props: {
  router: Pick<CommandRouter, 'state' | 'run'>;
  /** The emulator is the selected target. */
  selected: boolean;
  lifecycle: Lifecycle;
  /** The emulator holds a card, also after a failed boot: then it is Stop that applies. */
  cardHeld: boolean;
}): JSX.Element {
  const state = () => props.router.state('start-emulator');
  return (
    <Show when={props.selected && isStopped(props.lifecycle, props.cardHeld) && state().visible}>
      <button
        type="button"
        class="start-emulator"
        disabled={!state().enabled}
        title={state().reason}
        onClick={() => props.router.run('start-emulator')}
      >
        {labelOf('start-emulator')}
      </button>
    </Show>
  );
}
