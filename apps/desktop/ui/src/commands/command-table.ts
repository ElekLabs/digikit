// The commands of the workbench, once. Every surface is derived from this table: the shortcuts (shortcuts.ts), the native menu
// (native-menu.ts), the Workspace and Run menus, Settings › Layout and the title bar. A command is a session command (`session`: what
// `submit` and `explain` take) or an action of an owner (the layout, the pause owner, the rename popover), which the router finds by id
// (command-router.ts). Accelerators are in Tauri's format ("CmdOrCtrl+Shift+S"). Close Workspace has no accelerator: Ctrl/Cmd+W stays
// Close Window.
import type { Command } from '../session/command';

export type CommandGroup = 'workspace' | 'run' | 'pane' | 'view';

export interface CommandSpec {
  label: string;
  accelerator?: string;
  group: CommandGroup;
  /** The session command it submits; `arg` is the root of Open Recent. A command without one is an owner's action. */
  session?: (arg?: string) => Command;
}

export const commandTable = {
  new: { label: 'New Workspace…', accelerator: 'CmdOrCtrl+N', group: 'workspace', session: () => ({ kind: 'new' }) },
  open: {
    label: 'Open…',
    accelerator: 'CmdOrCtrl+O',
    group: 'workspace',
    session: (root) => (root === undefined ? { kind: 'open' } : { kind: 'open', root }),
  },
  save: { label: 'Save', accelerator: 'CmdOrCtrl+S', group: 'workspace', session: () => ({ kind: 'save' }) },
  'save-as': {
    label: 'Save As…',
    accelerator: 'CmdOrCtrl+Shift+S',
    group: 'workspace',
    session: () => ({ kind: 'saveAs' }),
  },
  // the popover takes the name: the owner opens it where the planner enables Rename
  rename: { label: 'Rename…', group: 'workspace' },
  close: { label: 'Close Workspace', group: 'workspace', session: () => ({ kind: 'close' }) },
  reload: {
    label: 'Reload',
    accelerator: 'CmdOrCtrl+R',
    group: 'run',
    session: () => ({ kind: 'reload', cold: false }),
  },
  'cold-boot': {
    label: 'Cold Boot',
    accelerator: 'CmdOrCtrl+Alt+R',
    group: 'run',
    session: () => ({ kind: 'reload', cold: true }),
  },
  'rebuild-modules': {
    label: 'Rebuild Modules',
    accelerator: 'CmdOrCtrl+Shift+R',
    group: 'run',
    session: () => ({ kind: 'rebuildModules' }),
  },
  pause: { label: 'Pause/Run', accelerator: 'CmdOrCtrl+.', group: 'run' },
  sidebar: { label: 'Sidebar', accelerator: 'CmdOrCtrl+0', group: 'pane' },
  instruments: { label: 'Instruments', accelerator: 'CmdOrCtrl+J', group: 'pane' },
  inspector: { label: 'Inspector', accelerator: 'CmdOrCtrl+Alt+0', group: 'pane' },
  'use-layout-default': { label: 'Use Layout as Default', group: 'view' },
  'reset-layout': { label: 'Reset Layout', group: 'view' },
} as const satisfies Record<string, CommandSpec>;

export type CommandId = keyof typeof commandTable;

export const commandIds = Object.keys(commandTable) as CommandId[];
export const isCommandId = (id: string): id is CommandId => Object.hasOwn(commandTable, id);

export const specOf = (id: CommandId): CommandSpec => commandTable[id];
export const labelOf = (id: CommandId) => commandTable[id].label;
export const idsOf = (group: CommandGroup) => commandIds.filter((id) => commandTable[id].group === group);

/** The session command of `id`, if it is one; `arg` is the root of Open Recent. */
export const sessionCommandOf = (id: CommandId, arg?: string): Command | undefined => specOf(id).session?.(arg);

/** Where the native menu (macOS) carries commands: in order, with the Open Recent submenu and separators. The rest are in the page. */
export const menuLayout = {
  File: ['new', 'open', 'recent', '-', 'save', 'save-as', 'rename', 'close', '-'],
  View: ['sidebar', 'instruments', 'inspector', '-', 'use-layout-default', 'reset-layout', '-'],
} as const satisfies Record<string, readonly (CommandId | 'recent' | '-')[]>;

/** The commands the native menu owns on macOS: the page does not handle their keys there. */
export const nativeIds: ReadonlySet<string> = new Set(Object.values(menuLayout).flat());
