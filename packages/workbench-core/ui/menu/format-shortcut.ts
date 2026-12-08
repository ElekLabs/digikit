// One source format for shortcuts: the Tauri accelerator string ("CmdOrCtrl+Shift+S"). The native menu takes it as it is; the in-app menu
// shows it through this function: glyphs on macOS, words elsewhere.
import type { Platform } from '../../src/platform.ts';

const MAC_MODIFIERS: Record<string, string> = { ctrl: '⌃', alt: '⌥', option: '⌥', shift: '⇧', cmd: '⌘', super: '⌘' };
const MAC_ORDER = ['⌃', '⌥', '⇧', '⌘'];

export function formatShortcut(accelerator: string, platform: Platform): string {
  const parts = accelerator.split('+');
  const key = parts.pop() ?? '';
  const mac = platform === 'macos';
  const names = parts.map((part) => {
    const lower = part.toLowerCase();
    if (lower === 'cmdorctrl' || lower === 'commandorcontrol') return mac ? '⌘' : 'Ctrl';
    if (mac) return MAC_MODIFIERS[lower] ?? part;
    return lower === 'cmd' || lower === 'super' ? 'Super' : lower === 'option' ? 'Alt' : part;
  });
  if (mac) {
    names.sort((a, b) => MAC_ORDER.indexOf(a) - MAC_ORDER.indexOf(b));
    return `${names.join('')}${key.toUpperCase()}`;
  }
  const order = ['Ctrl', 'Alt', 'Shift', 'Super'];
  names.sort((a, b) => order.indexOf(a) - order.indexOf(b));
  return [...names, key.length === 1 ? key.toUpperCase() : key].join('+');
}
