import { expect, test } from 'vitest';
import { formatShortcut } from '../ui/menu/format-shortcut.ts';

test('macOS shows glyphs in the system order', () => {
  expect(formatShortcut('CmdOrCtrl+Shift+S', 'macos')).toBe('⇧⌘S');
  expect(formatShortcut('CmdOrCtrl+Alt+R', 'macos')).toBe('⌥⌘R');
  expect(formatShortcut('CmdOrCtrl+N', 'macos')).toBe('⌘N');
});

test('Windows and Linux show words', () => {
  expect(formatShortcut('CmdOrCtrl+Shift+S', 'windows')).toBe('Ctrl+Shift+S');
  expect(formatShortcut('CmdOrCtrl+Alt+R', 'linux')).toBe('Ctrl+Alt+R');
  expect(formatShortcut('Shift+CmdOrCtrl+S', 'linux')).toBe('Ctrl+Shift+S');
});
