// What the Workspace menu shows, from the workspace's state: pure, so a test reads the list without a DOM. The commands of the command table
// (commands/command-table.ts: labels, shortcuts, state) are the same ones the native File menu carries.
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { Command } from '../session/command';
import { holdNote, row } from '../hold-note';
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
    checkpointMs?: number;
    hasCheckpoint: boolean;
  };
  edited: boolean;
  recent: { name: string; root: string; device?: string }[];
}

export interface WorkspaceMenuActions {
  /** Run a command of the table through the router (`arg`: the root of Open Recent). */
  run(id: CommandId, arg?: string): void;
  revert(): void;
}

const clock = (at: Date) => `${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`;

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
  const { explain } = state;
  const items: MenuItem[] = [];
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
  items.push(command(state, actions, 'close'));
  return [...holdNote(holders), ...items];
}
