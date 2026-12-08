// The View commands, once. The native View menu (macOS, src-tauri/src/workspace_menu.rs VIEW_ACTIONS and PANE_ACTIONS) and Settings › Layout
// carry the same ids, labels and accelerators; change one here and in those lists together. The layout commands have no shortcut.
export const viewCommands = {
  'use-layout-default': { label: 'Use Layout as Default' },
  'reset-layout': { label: 'Reset Layout' },
} as const satisfies Record<string, { label: string }>;

export type ViewCommandId = keyof typeof viewCommands;

export const isViewCommand = (id: string): id is ViewCommandId => Object.hasOwn(viewCommands, id);

/** The pane toggles: check items in the native View menu (macOS, which then owns the key) and toggles in Settings › Layout. */
export const paneCommands = {
  sidebar: { label: 'Sidebar', accelerator: 'CmdOrCtrl+0' },
  instruments: { label: 'Instruments', accelerator: 'CmdOrCtrl+J' },
  inspector: { label: 'Inspector', accelerator: 'CmdOrCtrl+Alt+0' },
} as const satisfies Record<string, { label: string; accelerator: string }>;

export type PaneCommandId = keyof typeof paneCommands;

export const isPaneCommand = (id: string): id is PaneCommandId => Object.hasOwn(paneCommands, id);
