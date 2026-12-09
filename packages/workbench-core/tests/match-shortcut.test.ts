import { expect, test } from 'vitest';
import { matchShortcut, type KeyEventLike } from '../ui/menu/match-shortcut.ts';

const ev = (key: string, mods: Partial<KeyEventLike> = {}): KeyEventLike => ({
  key,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

test('CmdOrCtrl is Command on macOS and Control elsewhere', () => {
  expect(matchShortcut(ev('r', { metaKey: true }), 'CmdOrCtrl+R', 'macos')).toBe(true);
  expect(matchShortcut(ev('r', { ctrlKey: true }), 'CmdOrCtrl+R', 'macos')).toBe(false);
  expect(matchShortcut(ev('r', { ctrlKey: true }), 'CmdOrCtrl+R', 'windows')).toBe(true);
  expect(matchShortcut(ev('r', { metaKey: true }), 'CmdOrCtrl+R', 'linux')).toBe(false);
});

test('Shift and Alt are matched exactly', () => {
  const ctrl = { ctrlKey: true };
  expect(matchShortcut(ev('R', { ...ctrl, shiftKey: true }), 'CmdOrCtrl+R', 'linux')).toBe(false);
  expect(matchShortcut(ev('R', { ...ctrl, shiftKey: true }), 'CmdOrCtrl+Shift+R', 'linux')).toBe(true);
  expect(matchShortcut(ev('r', { ...ctrl, altKey: true }), 'CmdOrCtrl+R', 'linux')).toBe(false);
  expect(matchShortcut(ev('r', { ...ctrl, altKey: true }), 'CmdOrCtrl+Alt+R', 'linux')).toBe(true);
  expect(matchShortcut(ev('r'), 'CmdOrCtrl+R', 'linux')).toBe(false);
});

test('the physical key wins where Alt changes the character', () => {
  const mac = { metaKey: true, altKey: true };
  expect(matchShortcut({ ...ev('®', mac), code: 'KeyR' }, 'CmdOrCtrl+Alt+R', 'macos')).toBe(true);
  expect(matchShortcut({ ...ev('º', mac), code: 'Digit0' }, 'CmdOrCtrl+Alt+0', 'macos')).toBe(true);
  expect(matchShortcut({ ...ev('.', { metaKey: true }), code: 'Period' }, 'CmdOrCtrl+.', 'macos')).toBe(true);
});
