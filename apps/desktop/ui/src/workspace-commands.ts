// The workspace commands, once: the in-app menu and the native File menu (src-tauri/src/workspace_menu.rs ACTIONS) carry the same ids,
// labels and accelerators (Tauri's format, "CmdOrCtrl+Shift+S"). Change one here and in that list together. Close Workspace has no
// accelerator: Ctrl/Cmd+W stays Close Window.
import type { Command } from './session/command';

export const workspaceCommands = {
  new: { label: 'New Workspace…', accelerator: 'CmdOrCtrl+N' },
  open: { label: 'Open…', accelerator: 'CmdOrCtrl+O' },
  save: { label: 'Save', accelerator: 'CmdOrCtrl+S' },
  'save-as': { label: 'Save As…', accelerator: 'CmdOrCtrl+Shift+S' },
  rename: { label: 'Rename…' },
  close: { label: 'Close Workspace' },
} as const satisfies Record<string, { label: string; accelerator?: string }>;

export type WorkspaceCommandId = keyof typeof workspaceCommands;

/**
 * The native File menu's item states: each item is enabled where the planner enables its command, so a native item is never live where the
 * in-app row is grey. The native menu cannot hide an item: a hidden command is a disabled item.
 */
export function nativeStates(explain: (command: Command) => { enabled: boolean }): Record<WorkspaceCommandId, boolean> {
  const ids = Object.keys(workspaceCommands) as WorkspaceCommandId[];
  return Object.fromEntries(ids.map((id) => [id, explain(commandOf(id)).enabled])) as Record<
    WorkspaceCommandId,
    boolean
  >;
}

/** The session command of a menu id: what `explain` is asked about it. Rename takes its name from the popover, so the question has none. */
export function commandOf(id: WorkspaceCommandId): Command {
  switch (id) {
    case 'save-as':
      return { kind: 'saveAs' };
    case 'rename':
      return { kind: 'rename', name: '' };
    default:
      return { kind: id };
  }
}
