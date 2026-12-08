// What the Target menu lists, from the app's state and the open workspace's: pure, so a test reads the list without a DOM.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { holdNote } from './hold-note';
import type { Explained } from './session/planner';

export interface TargetMenuState {
  current: Target;
  /** The app has an emulator (the site has none). */
  emulator: boolean;
  /** The ports to list, and the label of each. */
  ports: string[];
  labels: Record<string, string>;
  emulatorDetail?: string;
  /** The planner's answer for Set Up Emulator: visible when the open workspace has no emulator section (the Emulator entry sets one up instead of switching to it), grey with its reason when it cannot act now. */
  setUp: Explained;
  /** What the workspace saw on its device last, shown on the device it is using. */
  hardwareDetail?: string;
  /** The connected device is another model than the workspace's. */
  warning?: string;
}

export interface TargetMenuActions {
  pick(target: Target): void;
  setUpEmulator(): void;
  rescan(): void;
}

export function targetMenuItems(state: TargetMenuState, actions: TargetMenuActions): MenuItem[] {
  const t = state.current;
  const device = (port: string): MenuItem => {
    const here = t.kind === 'midi' && t.port === port;
    return {
      kind: 'check',
      label: state.labels[port] ?? port,
      checked: here,
      detail: here ? state.hardwareDetail : undefined,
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
                detail: state.emulatorDetail,
                toggle: () => actions.pick({ kind: 'emulator' }),
              },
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
