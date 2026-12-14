// What the Target menu lists, from the app's state and the open workspace's: pure, so a test reads the list without a DOM.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { holdNote } from '../hold-note';
import type { Explained } from '../session/planner';
import type { Lifecycle } from '../session/target/target';

/** What the menu says of a target's own state. */
const LIFECYCLE: Record<Lifecycle, string> = { stopped: 'Stopped', starting: 'Starting…', running: 'Running' };

export interface TargetMenuState {
  current: Target;
  /** The app has an emulator (the site has none). */
  emulator: boolean;
  /** The ports to list, and the label of each. */
  ports: string[];
  labels: Record<string, string>;
  emulatorDetail?: string;
  /** Where the emulator is in its own life: it boots, runs and stops whichever target is selected. */
  emulatorLifecycle: Lifecycle;
  /** The planner's answer for a pick of the target now: where it waits, the row says so and is grey. */
  pick(target: Target): Explained;
  /** The planner's answer for Stop Emulator. */
  stop: Explained;
  /** The planner's answer for Set Up Emulator: visible when the open workspace has no emulator section (the Emulator entry sets one up instead of switching to it), grey with its reason when it cannot act now. */
  setUp: Explained;
  /** What the workspace saw on its device last, shown on the device it is using. */
  hardwareDetail?: string;
  /** The connected device is another model than the workspace's. */
  warning?: string;
}

export interface TargetMenuActions {
  pick(target: Target): void;
  stopEmulator(): void;
  setUpEmulator(): void;
  rescan(): void;
}

export function targetMenuItems(state: TargetMenuState, actions: TargetMenuActions): MenuItem[] {
  const t = state.current;
  const emulatorPick = state.pick({ kind: 'emulator' });
  const device = (port: string): MenuItem => {
    const here = t.kind === 'midi' && t.port === port;
    const pick = state.pick({ kind: 'midi', port });
    return {
      kind: 'check',
      label: state.labels[port] ?? port,
      checked: here,
      detail: pick.enabled ? (here ? state.hardwareDetail : undefined) : pick.reason,
      disabled: !pick.enabled,
      title: pick.reason,
      toggle: () => actions.pick({ kind: 'midi', port }),
    };
  };
  return [
    ...(state.emulator && state.setUp.visible && !state.setUp.enabled ? holdNote([state.setUp.holder]) : []),
    ...(state.emulator
      ? ([
          { kind: 'header', label: 'EMULATOR' },
          state.setUp.visible
            ? {
                kind: 'action',
                id: 'set-up-emulator',
                label: 'Set Up Emulator…',
                disabled: !state.setUp.enabled,
                title: state.setUp.reason,
                run: actions.setUpEmulator,
              }
            : {
                kind: 'check',
                label: 'Emulator',
                checked: t.kind === 'emulator',
                // the state is the emulator's own; a pick that waits says where
                detail: emulatorPick.enabled
                  ? [LIFECYCLE[state.emulatorLifecycle], state.emulatorDetail].filter(Boolean).join(' · ')
                  : emulatorPick.reason,
                disabled: !emulatorPick.enabled,
                title: emulatorPick.reason,
                toggle: () => actions.pick({ kind: 'emulator' }),
              },
          ...(state.stop.visible
            ? ([
                {
                  kind: 'action',
                  id: 'stop-emulator',
                  label: 'Stop Emulator',
                  disabled: !state.stop.enabled,
                  title: state.stop.reason,
                  run: actions.stopEmulator,
                },
              ] satisfies MenuItem[])
            : []),
          { kind: 'separator' },
        ] satisfies MenuItem[])
      : []),
    { kind: 'header', label: 'DEVICES' },
    ...(state.warning ? ([{ kind: 'info', label: state.warning }] satisfies MenuItem[]) : []),
    ...(state.ports.length ? state.ports.map(device) : ([{ kind: 'info', label: 'No devices' }] satisfies MenuItem[])),
    { kind: 'separator' },
    { kind: 'action', id: 'rescan', label: 'Rescan Devices', run: actions.rescan },
  ];
}
