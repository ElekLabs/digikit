// The View commands, once: the layout commands of the app. The native View menu (macOS, src-tauri/src/workspace_menu.rs VIEW_ACTIONS) and
// Settings › Layout carry the same ids and labels; change one here and in that list together. They have no shortcut.
export const viewCommands = {
  'use-layout-default': { label: 'Use Layout as Default' },
  'reset-layout': { label: 'Reset Layout' },
} as const satisfies Record<string, { label: string }>;

export type ViewCommandId = keyof typeof viewCommands;

export const isViewCommand = (id: string): id is ViewCommandId => Object.hasOwn(viewCommands, id);
