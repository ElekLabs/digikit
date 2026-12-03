// The shortcuts of the workbench, one table. The workspace commands (workspace-commands.ts) are native menu items on macOS and handled here
// elsewhere, and so are the pane toggles (the native View menu); the run commands are always handled here. Accelerators are in Tauri's format ("CmdOrCtrl+Shift+R").
import { matchShortcut, type KeyEventLike } from '@digi/workbench-core/ui/menu/match-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { isPaneCommand, paneCommands, viewCommands, type ViewCommandId } from './view-commands';
import { workspaceCommands, type WorkspaceCommandId } from './workspace-commands';

/** The emulator commands: always handled in the page. */
export const runCommands = {
  reload: { label: 'Reload', accelerator: 'CmdOrCtrl+R' },
  'cold-boot': { label: 'Cold Boot', accelerator: 'CmdOrCtrl+Alt+R' },
  'rebuild-modules': { label: 'Rebuild Modules', accelerator: 'CmdOrCtrl+Shift+R' },
  pause: { label: 'Pause/Run', accelerator: 'CmdOrCtrl+.' },
} as const satisfies Record<string, { label: string; accelerator: string }>;

export const appCommands = {
  ...runCommands,
  // the pane toggles and the layout commands (view-commands.ts): in the native View menu on macOS and in Settings › Layout
  ...paneCommands,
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

/** `nativeMenu`: the host has the native menu (macOS in the app; the browser preview has none). */
export function shortcutTable(platform: Platform, nativeMenu = platform === 'macos'): Shortcut[] {
  const workspace = (Object.entries(workspaceCommands) as [WorkspaceCommandId, { accelerator?: string }][]).flatMap(
    ([id, spec]) => (spec.accelerator ? [{ id, accelerator: spec.accelerator, native: nativeMenu }] : []),
  );
  const app = (Object.entries(appCommands) as [AppCommandId, { accelerator?: string }][]).flatMap(([id, spec]) =>
    spec.accelerator ? [{ id, accelerator: spec.accelerator, native: nativeMenu && isPaneCommand(id) }] : [],
  );
  return [...workspace, ...app];
}

/** The command a key event runs in the app, if any. A native shortcut is the menu's: never matched here, so it fires once. */
export function resolveShortcut(
  event: KeyEventLike,
  platform: Platform,
  nativeMenu = platform === 'macos',
): ShortcutId | undefined {
  return shortcutTable(platform, nativeMenu).find((s) => !s.native && matchShortcut(event, s.accelerator, platform))
    ?.id;
}

/**
 * The webview's own reload and zoom-reset chords (no native menu on Windows and Linux): suppressed whatever the focus; only our command is skipped.
 * Never a chord the native menu owns: WKWebView reports a key the page prevented as handled, so the menu item would not fire.
 */
export function isBrowserChord(event: KeyEventLike, platform: Platform, nativeMenu = platform === 'macos'): boolean {
  if (shortcutTable(platform, nativeMenu).some((s) => s.native && matchShortcut(event, s.accelerator, platform)))
    return false;
  if (event.key === 'F5') return true;
  const mod = platform === 'macos' ? event.metaKey : event.ctrlKey;
  return mod && !event.altKey && /^(r|0)$/i.test(event.key);
}
