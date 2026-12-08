// Whether a key event is an accelerator ("CmdOrCtrl+Alt+R", the format of format-shortcut.ts). The in-app shortcut handler uses it where
// there is no native menu. CmdOrCtrl is Command on macOS and Control elsewhere; all four modifiers are matched exactly, so
// CmdOrCtrl+R and CmdOrCtrl+Shift+R never both fire.
import type { Platform } from '../../src/platform.ts';

export interface KeyEventLike {
  key: string;
  /** The physical key: with Alt held the layout changes `key` on macOS ("®" for Alt+R), the code does not. */
  code?: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}

const CODE_KEYS: Record<string, string> = { Period: '.', Comma: ',', Slash: '/', Minus: '-', Equal: '=' };

function eventKey(event: KeyEventLike): string {
  const code = event.code ?? '';
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1]!.toLowerCase();
  const digit = /^Digit(\d)$/.exec(code);
  if (digit) return digit[1]!;
  return CODE_KEYS[code] ?? event.key.toLowerCase();
}

export function matchShortcut(event: KeyEventLike, accelerator: string, platform: Platform): boolean {
  const parts = accelerator.split('+');
  const key = (parts.pop() ?? '').toLowerCase();
  const mac = platform === 'macos';
  const want = { meta: false, ctrl: false, shift: false, alt: false };
  for (const part of parts) {
    switch (part.toLowerCase()) {
      case 'cmdorctrl':
      case 'commandorcontrol':
        want[mac ? 'meta' : 'ctrl'] = true;
        break;
      case 'cmd':
      case 'command':
      case 'super':
        want.meta = true;
        break;
      case 'ctrl':
      case 'control':
        want.ctrl = true;
        break;
      case 'shift':
        want.shift = true;
        break;
      case 'alt':
      case 'option':
        want.alt = true;
        break;
      default:
        return false;
    }
  }
  return (
    event.metaKey === want.meta &&
    event.ctrlKey === want.ctrl &&
    event.shiftKey === want.shift &&
    event.altKey === want.alt &&
    eventKey(event) === key
  );
}
