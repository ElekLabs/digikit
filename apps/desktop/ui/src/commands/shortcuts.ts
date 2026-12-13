// The shortcuts of the workbench, derived from the command table. A command in the native menu (macOS in the app) is handled there; the
// rest, and every command elsewhere, in the page. Accelerators are in Tauri's format ("CmdOrCtrl+Shift+R").
import { matchShortcut, type KeyEventLike } from '@digi/workbench-core/ui/menu/match-shortcut.ts';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { commandIds, nativeIds, specOf, type CommandId } from './command-table';

export type ShortcutId = CommandId;

export interface Shortcut {
  id: ShortcutId;
  accelerator: string;
  /** The native menu carries it: the app does not handle the key itself. */
  native: boolean;
}

/** `nativeMenu`: the host has the native menu (macOS in the app; the browser preview has none). */
export function shortcutTable(platform: Platform, nativeMenu = platform === 'macos'): Shortcut[] {
  return commandIds.flatMap((id) => {
    const { accelerator } = specOf(id);
    return accelerator ? [{ id, accelerator, native: nativeMenu && nativeIds.has(id) }] : [];
  });
}

/** The key of a command as the platform writes it (⌘J, Ctrl+J). */
export const keyOf = (id: CommandId, platform: Platform) => formatShortcut(specOf(id).accelerator ?? '', platform);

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
