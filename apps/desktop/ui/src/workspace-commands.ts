// The workspace commands, once: the in-app menu and the native File menu (src-tauri/src/workspace_menu.rs ACTIONS) carry the same ids,
// labels and accelerators (Tauri's format, "CmdOrCtrl+Shift+S"). Change one here and in that list together. Close Workspace has no
// accelerator: Ctrl/Cmd+W stays Close Window.
export const workspaceCommands = {
  new: { label: 'New Workspace…', accelerator: 'CmdOrCtrl+N' },
  open: { label: 'Open…', accelerator: 'CmdOrCtrl+O' },
  save: { label: 'Save', accelerator: 'CmdOrCtrl+S' },
  'save-as': { label: 'Save As…', accelerator: 'CmdOrCtrl+Shift+S' },
  rename: { label: 'Rename…' },
  close: { label: 'Close Workspace' },
  attach: { label: 'Attach File…' },
} as const satisfies Record<string, { label: string; accelerator?: string }>;

export type WorkspaceCommandId = keyof typeof workspaceCommands;
