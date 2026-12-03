// What the Workspace menu shows, from the workspace's state: pure, so a test reads the list without a DOM. The commands and their
// shortcuts come from workspace-commands.ts, the same ones the native File menu carries.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import { fileManagerName, type Platform } from '@digi/workbench-core/platform.ts';
import { workspaceCommands, type WorkspaceCommandId } from './workspace-commands';

export interface WorkspaceMenuState {
  platform: Platform;
  name: string;
  /** The selected target: the emulator-only items (start, revert, firmware) show only for the emulator. */
  targetKind: 'emulator' | 'device';
  /** A saved workspace or a draft is open. */
  open: boolean;
  saved?: {
    device: string;
    target: 'emulator' | 'device';
    firmwarePath: string;
    /** The document has an emulator section: a hardware-only workspace has none, and the emulator's items are hidden. */
    hasEmulator: boolean;
    checkpointMs?: number;
    hasCheckpoint: boolean;
    attachments: { name: string }[];
  };
  mounted: boolean;
  edited: boolean;
  disabled: boolean;
  watching: boolean;
  recent: { name: string; root: string; device?: string }[];
}

export interface WorkspaceMenuActions {
  run(id: WorkspaceCommandId): void;
  openRecent(root: string): void;
  revert(): void;
  start(): void;
  toggleWatching(): void;
  changeFirmware(): void;
  revealFirmware(): void;
  openAttachment(index: number): void;
}

const clock = (at: Date) => `${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`;
const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

function command(
  state: WorkspaceMenuState,
  actions: WorkspaceMenuActions,
  id: WorkspaceCommandId,
  disabled = false,
): MenuItem {
  const spec: { label: string; accelerator?: string } = workspaceCommands[id];
  return {
    kind: 'action',
    id,
    label: spec.label,
    shortcut: spec.accelerator ? formatShortcut(spec.accelerator, state.platform) : undefined,
    disabled: state.disabled || disabled,
    run: () => actions.run(id),
  };
}

export function workspaceMenuHeader(state: WorkspaceMenuState) {
  const saved = state.saved;
  const time = saved?.checkpointMs === undefined ? '' : ` ${clock(new Date(saved.checkpointMs))}`;
  const summary = saved
    ? `${saved.device.toUpperCase()} · ${saved.target === 'emulator' ? 'Emulator' : 'Device'} · ${saved.hasCheckpoint ? `Checkpoint${time}` : 'No checkpoint'}`
    : 'No checkpoint';
  return { name: state.name, edited: state.edited, summary };
}

export function workspaceMenuItems(state: WorkspaceMenuState, actions: WorkspaceMenuActions): MenuItem[] {
  const { saved } = state;
  const items: MenuItem[] = [];
  const emulator = state.targetKind === 'emulator' && (saved?.hasEmulator ?? true);
  if (emulator && saved && !state.mounted) {
    items.push(
      { kind: 'action', id: 'start', label: 'Start Emulator', disabled: state.disabled, run: actions.start },
      { kind: 'separator' },
    );
  }
  items.push(
    command(state, actions, 'new'),
    command(state, actions, 'open'),
    {
      kind: 'submenu',
      label: 'Open Recent',
      items: state.recent.length
        ? state.recent.map((entry): MenuItem => ({
            kind: 'action',
            id: `recent:${entry.root}`,
            label: entry.name,
            // the muted right column of a row: the device here
            shortcut: entry.device?.toUpperCase(),
            disabled: state.disabled,
            run: () => actions.openRecent(entry.root),
          }))
        : [{ kind: 'info', label: 'No recent workspaces' }],
    },
    { kind: 'separator' },
    command(state, actions, 'save'),
    command(state, actions, 'save-as'),
    command(state, actions, 'rename', !state.open),
  );
  if (emulator && saved && state.mounted) {
    items.push({
      kind: 'action',
      id: 'revert',
      label: 'Revert to Checkpoint',
      disabled: state.disabled,
      run: actions.revert,
    });
  }
  items.push(command(state, actions, 'close', !state.open), { kind: 'separator' });
  if (emulator)
    items.push({
      kind: 'submenu',
      label: 'Firmware',
      detail: saved ? fileName(saved.firmwarePath) : undefined,
      items: [
        { kind: 'check', label: 'Reload on Change', checked: state.watching, toggle: actions.toggleWatching },
        {
          kind: 'action',
          id: 'change-firmware',
          label: 'Change Firmware…',
          // always available: a file picked during a start stops it (the owner cancels the running jobs) and takes the new file
          disabled: false,
          run: actions.changeFirmware,
        },
        { kind: 'separator' },
        {
          kind: 'action',
          id: 'reveal-firmware',
          label: `Show in ${fileManagerName(state.platform)}`,
          disabled: state.disabled || !saved,
          run: actions.revealFirmware,
        },
      ],
    });
  items.push(command(state, actions, 'attach', !saved));
  if (saved?.attachments.length) {
    saved.attachments.forEach((item, index) =>
      items.push({
        kind: 'action',
        id: `attachment:${index}`,
        label: item.name,
        disabled: state.disabled,
        run: () => actions.openAttachment(index),
      }),
    );
  } else items.push({ kind: 'info', label: 'No attachments' });
  return items;
}
