// The shortcuts of the workbench, one table. The workspace commands (workspace-commands.ts) are native menu items on macOS and handled here
// elsewhere; the run and panel commands are always handled here. Accelerators are in Tauri's format ("CmdOrCtrl+Shift+R").
import { matchShortcut, type KeyEventLike } from '@digi/workbench-core/ui/menu/match-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { viewCommands, type ViewCommandId } from './view-commands';
import { workspaceCommands, type WorkspaceCommandId } from './workspace-commands';

export const appCommands = {
  reload: { label: 'Reload', accelerator: 'CmdOrCtrl+R' },
  'cold-boot': { label: 'Cold Boot', accelerator: 'CmdOrCtrl+Alt+R' },
  'rebuild-modules': { label: 'Rebuild Modules', accelerator: 'CmdOrCtrl+Shift+R' },
  pause: { label: 'Pause/Run', accelerator: 'CmdOrCtrl+.' },
  instruments: { label: 'Instruments', accelerator: 'CmdOrCtrl+J' },
  sidebar: { label: 'Sidebar', accelerator: 'CmdOrCtrl+0' },
  inspector: { label: 'Inspector', accelerator: 'CmdOrCtrl+Alt+0' },
  // the View commands (view-commands.ts): in the native View menu on macOS and in Settings › Layout; no shortcut
  ...viewCommands,
} as const satisfies Record<string, { label: string; accelerator?: string }>;

export type AppCommandId = keyof typeof appCommands;
/** The app commands that have a shortcut. */
export type KeyedCommandId = Exclude<AppCommandId, ViewCommandId>;
export type ShortcutId = AppCommandId | WorkspaceCommandId;

export interface Shortcut {
  id: ShortcutId;
  accelerator: string;
  /** The native menu carries it: the app does not handle the key itself. */
  native: boolean;
}

export function shortcutTable(platform: Platform): Shortcut[] {
  const workspace = (Object.entries(workspaceCommands) as [WorkspaceCommandId, { accelerator?: string }][]).flatMap(
    ([id, spec]) => (spec.accelerator ? [{ id, accelerator: spec.accelerator, native: platform === 'macos' }] : []),
  );
  const app = (Object.entries(appCommands) as [AppCommandId, { accelerator?: string }][]).flatMap(([id, spec]) =>
    spec.accelerator ? [{ id, accelerator: spec.accelerator, native: false }] : [],
  );
  return [...workspace, ...app];
}

/** The command a key event runs in the app, if any. A native shortcut is the menu's: never matched here, so it fires once. */
export function resolveShortcut(event: KeyEventLike, platform: Platform): ShortcutId | undefined {
  return shortcutTable(platform).find((s) => !s.native && matchShortcut(event, s.accelerator, platform))?.id;
}

/** The webview's own reload and zoom-reset chords (no native menu on Windows and Linux): always suppressed, whatever the focus; only our command is skipped. */
export function isBrowserChord(event: KeyEventLike, platform: Platform): boolean {
  if (event.key === 'F5') return true;
  const mod = platform === 'macos' ? event.metaKey : event.ctrlKey;
  return mod && !event.altKey && /^(r|0)$/i.test(event.key);
}
