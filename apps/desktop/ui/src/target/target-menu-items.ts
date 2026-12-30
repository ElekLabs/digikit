// What the Target menu lists, from the app's state and the open workspace's: pure, so a test reads the list without a DOM.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { Connection } from '@digi/workbench-core/transfer/connection-core.ts';
import { fileManagerName, type Platform } from '@digi/workbench-core/platform.ts';
import type { Command } from '../session/command';
import { holdNote, row } from '../hold-note';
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
  /** The emulator holds a card, also after a failed boot. */
  cardHeld: boolean;
  /** The label of the running job on the target, the session's own included. */
  targetJob?: string;
  /** The planner's answer for a pick of the target now: where it waits, the row says so and is grey. */
  pick(target: Target): Explained;
  /** The planner's answers for Start and Stop Emulator: they share one row. */
  start: Explained;
  stop: Explained;
  /** The planner's answer for the commands of the Firmware and Card submenus. */
  explain(command: Command): Explained;
  platform: Platform;
  /** Reload on Change is on. */
  watching: boolean;
  firmwarePath?: string;
  /** The device builds a card from a folder of WAV files (the path filesystem) and the runtime does it: Load Sample Folder is offered. */
  canLoadSampleFolder?: boolean;
  /** The planner's answer for Set Up Emulator: visible when the open workspace has no emulator section (the Emulator entry sets one up instead of switching to it), grey with its reason when it cannot act now. */
  setUp: Explained;
  /** What the workspace saw on its device last, shown on the device it is using. */
  hardwareDetail?: string;
  /** The connected device is another model than the workspace's. */
  warning?: string;
}

export interface TargetMenuActions {
  pick(target: Target): void;
  startEmulator(): void;
  stopEmulator(): void;
  setUpEmulator(): void;
  toggleWatching(): void;
  changeFirmware(): void;
  revealFirmware(): void;
  replaceCard(kind: 'image' | 'folder'): void;
  exportCard(): void;
  revealCard(): void;
  rescan(): void;
}

/** The emulator is stopped and can be started. A held card counts as running, so after a failed boot it is not. */
export const isStopped = (lifecycle: Lifecycle, cardHeld: boolean) => lifecycle === 'stopped' && !cardHeld;

/** The state of the title bar's dot: a selected emulator that is only stopped is `stopped` (grey), whatever the connection still says. */
export const dotState = (state: Connection['state'], target: Target['kind'], stopped: boolean) =>
  target === 'emulator' && stopped ? 'stopped' : state;

const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

/** Start Emulator or Stop Emulator, whichever the emulator's state asks for; neither where it is stopped and not selected. */
function startOrStop(state: TargetMenuState, actions: TargetMenuActions, holders: (string | undefined)[]): MenuItem[] {
  const { start, stop } = state;
  // after a failed boot Stop shows with a device selected too
  const running = !isStopped(state.emulatorLifecycle, state.cardHeld);
  if (start.visible && !running) {
    if (!start.enabled) holders.push(start.holder);
    return [{ kind: 'action', id: 'start-emulator', label: 'Start Emulator', ...row(start), run: actions.startEmulator }];
  }
  if (!stop.visible || !running) return [];
  if (!stop.enabled) holders.push(stop.holder);
  return [{ kind: 'action', id: 'stop-emulator', label: 'Stop Emulator', ...row(stop), run: actions.stopEmulator }];
}

/** The Firmware and Card submenus: the emulator's, shown where the planner offers their commands. */
function emulatorSubmenus(
  state: TargetMenuState,
  actions: TargetMenuActions,
  holders: (string | undefined)[],
): MenuItem[] {
  const explain = (command: Command) => {
    const explained = state.explain(command);
    if (explained.visible && !explained.enabled) holders.push(explained.holder);
    return explained;
  };
  const items: MenuItem[] = [];
  const change = explain({ kind: 'changeFirmware' });
  if (change.visible)
    items.push({
      kind: 'submenu',
      label: 'Firmware',
      detail: state.firmwarePath ? fileName(state.firmwarePath) : undefined,
      items: [
        { kind: 'check', label: 'Reload on Change', checked: state.watching, toggle: actions.toggleWatching },
        {
          kind: 'action',
          id: 'change-firmware',
          label: 'Change Firmware…',
          ...row(change),
          run: actions.changeFirmware,
        },
        { kind: 'separator' },
        {
          kind: 'action',
          id: 'reveal-firmware',
          label: `Show in ${fileManagerName(state.platform)}`,
          ...row(explain({ kind: 'revealFirmware' })),
          run: actions.revealFirmware,
        },
      ],
    });
  // the Card submenu is the emulator's: it shows where Replace does
  const replace = explain({ kind: 'replaceCard', source: 'image' });
  if (replace.visible) {
    items.push({
      kind: 'submenu',
      label: 'Card',
      items: [
        {
          kind: 'action',
          id: 'replace-card-image',
          label: 'Replace with Card Image…',
          ...row(replace),
          run: () => actions.replaceCard('image'),
        },
        ...(state.canLoadSampleFolder
          ? [
              {
                kind: 'action',
                id: 'load-sample-folder',
                label: 'Load Sample Folder…',
                ...row(
                  explain({ kind: 'replaceCard', source: 'folder' }),
                  'New card from a folder of WAV files. File N plays on track N.',
                ),
                run: () => actions.replaceCard('folder'),
              } satisfies MenuItem,
            ]
          : []),
        { kind: 'separator' },
        {
          kind: 'action',
          id: 'export-card',
          label: 'Export Card Image…',
          ...row(explain({ kind: 'exportCard' })),
          run: actions.exportCard,
        },
        {
          kind: 'action',
          id: 'reveal-card',
          label: `Show Card in ${fileManagerName(state.platform)}`,
          ...row(explain({ kind: 'revealCard' })),
          run: actions.revealCard,
        },
      ],
    });
  }
  return items;
}

export function targetMenuItems(state: TargetMenuState, actions: TargetMenuActions): MenuItem[] {
  const t = state.current;
  const holders: (string | undefined)[] = [];
  if (state.setUp.visible && !state.setUp.enabled) holders.push(state.setUp.holder);
  const emulatorItems = state.emulator
    ? [...startOrStop(state, actions, holders), ...emulatorSubmenus(state, actions, holders)]
    : [];
  const emulatorPick = state.pick({ kind: 'emulator' });
  if (state.emulator && !state.setUp.visible && !emulatorPick.enabled) holders.push(emulatorPick.holder);
  // a rescan reopens the port and does not queue as a pick does: it waits for every job on the target
  const rescan = state.targetJob
    ? { enabled: false, reason: `Wait for ${state.targetJob} to finish` }
    : { enabled: true };
  holders.push(state.targetJob);
  const device = (port: string): MenuItem => {
    const here = t.kind === 'midi' && t.port === port;
    const pick = state.pick({ kind: 'midi', port });
    if (!pick.enabled) holders.push(pick.holder);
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
  // built before the note: each grey row adds its holder
  const devices = state.ports.map(device);
  return [
    ...holdNote(holders),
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
          ...emulatorItems,
          { kind: 'separator' },
        ] satisfies MenuItem[])
      : []),
    { kind: 'header', label: 'DEVICES' },
    ...(state.warning ? ([{ kind: 'info', label: state.warning }] satisfies MenuItem[]) : []),
    ...(devices.length ? devices : ([{ kind: 'info', label: 'No devices' }] satisfies MenuItem[])),
    { kind: 'separator' },
    { kind: 'action', id: 'rescan', label: 'Rescan Devices', ...row(rescan), run: actions.rescan },
  ];
}
