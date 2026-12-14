// The page's key handler: a key that is a command's shortcut runs it through the router. The webview's own reload and zoom chords are
// stopped first; a native shortcut is the menu's and never matched here (shortcuts.ts).
import { menuOpen } from '@digi/workbench-core/ui/menu/menu-open.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import type { CommandRouter } from './command-router';
import type { CommandId } from './command-table';
import { isBrowserChord, resolveShortcut } from './shortcuts';

const typing = (target: EventTarget | null) =>
  target instanceof HTMLElement && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName));

export function createKeyHandler(options: {
  router: Pick<CommandRouter, 'run'>;
  platform: Platform;
  /** The host has the native menu (macOS in the app). */
  nativeMenu: boolean;
  /** A modal question or a dialog is open: it keeps its keys. */
  blocked(): boolean;
  /** The command is left to the browser here (the preview keeps the browser's own reload outside the emulator page). */
  declined(id: CommandId): boolean;
}): (event: KeyboardEvent) => void {
  const { router, platform, nativeMenu, blocked, declined } = options;
  return (event) => {
    // the webview's own reload and zoom chords never reach it; our command is dispatched only below
    if (isBrowserChord(event, platform, nativeMenu)) event.preventDefault();
    // a modal question, a text field or an open menu keeps its keys
    if (blocked() || typing(event.target) || menuOpen()) return;
    const id = resolveShortcut(event, platform, nativeMenu);
    if (!id || declined(id)) return;
    event.preventDefault();
    router.run(id);
  };
}
