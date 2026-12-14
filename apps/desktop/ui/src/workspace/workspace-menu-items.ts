// What the Workspace menu shows, from the workspace's state: pure, so a test reads the list without a DOM. The commands of the command table
// (commands/command-table.ts: labels, shortcuts, state) are the same ones the native File menu carries.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import { fileManagerName, type Platform } from '@digi/workbench-core/platform.ts';
import type { Command } from '../session/command';
import { holdNote } from '../hold-note';
import type { Explained } from '../session/planner';
import type { CommandState } from '../commands/command-router';
import { openRecent, specOf, type CommandId } from '../commands/command-table';

export interface WorkspaceMenuState {
  platform: Platform;
  name: string;
  /** What the planner says of a command now (`session/planner.ts`): every row's visibility, enabled state and reason come from it. */
  explain(command: Command): Explained;
  /** What the router says of a command of the table now (`arg`: the root of Open Recent). */
  command(id: CommandId, arg?: string): CommandState;
  /** The workspace has no target yet (`isEmpty`): the header says Empty. */
  empty: boolean;
  saved?: {
    device?: string;
    target: 'emulator' | 'device';
    firmwarePath: string;
    checkpointMs?: number;
    hasCheckpoint: boolean;
  };
  /** The device builds a card from a folder of WAV files (the path filesystem) and the runtime does it: Load Sample Folder is offered. */
  canLoadSampleFolder?: boolean;
  edited: boolean;
  watching: boolean;
  recent: { name: string; root: string; device?: string }[];
}

export interface WorkspaceMenuActions {
  /** Run a command of the table through the router (`arg`: the root of Open Recent). */
  run(id: CommandId, arg?: string): void;
  revert(): void;
  start(): void;
  toggleWatching(): void;
  changeFirmware(): void;
  revealFirmware(): void;
  replaceCard(kind: 'image' | 'folder'): void;
  exportCard(): void;
  revealCard(): void;
}

const clock = (at: Date) => `${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`;
const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

/** A row of a command: grey while the planner does not enable it, and then its tooltip says why. */
function row(
  explained: { enabled: boolean; reason?: string },
  detail?: string,
): { disabled: boolean; detail: string | undefined; title: string | undefined } {
  return {
    disabled: !explained.enabled,
    detail,
    title: explained.enabled ? undefined : explained.reason,
  };
}

function command(state: WorkspaceMenuState, actions: WorkspaceMenuActions, id: CommandId): MenuItem {
  const spec: { label: string; accelerator?: string } = specOf(id);
  return {
    kind: 'action',
    id,
    label: spec.label,
    shortcut: spec.accelerator ? formatShortcut(spec.accelerator, state.platform) : undefined,
    ...row(state.command(id)),
    run: () => actions.run(id),
  };
}

export function workspaceMenuHeader(state: WorkspaceMenuState) {
  const saved = state.saved;
  const time = saved?.checkpointMs === undefined ? '' : ` ${clock(new Date(saved.checkpointMs))}`;
  const summary =
    !state.empty && saved?.device
      ? `${saved.device.toUpperCase()} · ${saved.target === 'emulator' ? 'Emulator' : 'Device'} · ${saved.hasCheckpoint ? `Checkpoint${time}` : 'No checkpoint'}`
      : 'Empty';
  return { name: state.name, edited: state.edited, summary };
}

export function workspaceMenuItems(input: WorkspaceMenuState, actions: WorkspaceMenuActions): MenuItem[] {
  const holders: (string | undefined)[] = [];
  const state: WorkspaceMenuState = {
    ...input,
    explain(command) {
      const explained = input.explain(command);
      if (explained.visible && !explained.enabled) holders.push(explained.holder);
      return explained;
    },
    command(id, arg) {
      const now = input.command(id, arg);
      if (!now.enabled) holders.push(now.holder);
      return now;
    },
  };
  const { saved, explain } = state;
  const items: MenuItem[] = [];
  const start = explain({ kind: 'start' });
  if (start.visible) {
    items.push(
      { kind: 'action', id: 'start', label: 'Start Emulator', ...row(start), run: actions.start },
      { kind: 'separator' },
    );
  }
  items.push(
    command(state, actions, 'new'),
    command(state, actions, 'open'),
    {
      kind: 'submenu',
      label: openRecent.label,
      items: state.recent.length
        ? state.recent.map((entry): MenuItem => ({
            kind: 'action',
            id: `recent:${entry.root}`,
            label: entry.name,
            // the muted right column of a row: the device here
            shortcut: entry.device?.toUpperCase(),
            ...row(state.command('open', entry.root)),
            run: () => actions.run('open', entry.root),
          }))
        : [{ kind: 'info', label: openRecent.empty }],
    },
    { kind: 'separator' },
    command(state, actions, 'save'),
    command(state, actions, 'save-as'),
    command(state, actions, 'rename'),
  );
  const revert = explain({ kind: 'revert' });
  if (revert.visible) {
    items.push({ kind: 'action', id: 'revert', label: 'Revert to Checkpoint', ...row(revert), run: actions.revert });
  }
  items.push(command(state, actions, 'close'), { kind: 'separator' });
  const change = explain({ kind: 'changeFirmware' });
  if (change.visible)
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
  return [...holdNote(holders), ...items];
}
