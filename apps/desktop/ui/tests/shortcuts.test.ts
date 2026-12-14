import { expect, test } from 'vitest';
import { isBrowserChord, resolveShortcut, shortcutTable } from '../src/commands/shortcuts';

const ev = (
  key: string,
  mods: { meta?: boolean; ctrl?: boolean; shift?: boolean; alt?: boolean } = {},
  code?: string,
) => ({
  key,
  code,
  metaKey: !!mods.meta,
  ctrlKey: !!mods.ctrl,
  shiftKey: !!mods.shift,
  altKey: !!mods.alt,
});

test('workspace commands are native on macOS and in the app elsewhere; run commands are always in the app', () => {
  const native = (platform: 'macos' | 'linux') =>
    shortcutTable(platform)
      .filter((s) => s.native)
      .map((s) => s.id);
  expect(native('macos')).toEqual(['new', 'open', 'save', 'save-as', 'sidebar', 'instruments', 'inspector']);
  expect(native('linux')).toEqual([]);
});

test('the pane keys are the native View menu on macOS and the page elsewhere; a key has exactly one handler', () => {
  const pane = (platform: 'macos' | 'linux' | 'windows', nativeMenu?: boolean) =>
    shortcutTable(platform, nativeMenu).filter((s) => ['sidebar', 'instruments', 'inspector'].includes(s.id));
  expect(pane('macos').map((s) => s.native)).toEqual([true, true, true]);
  expect(pane('linux').map((s) => s.native)).toEqual([false, false, false]);
  expect(pane('windows').map((s) => s.native)).toEqual([false, false, false]);
  // the browser preview on a Mac has no native menu: the page handles the keys
  expect(pane('macos', false).map((s) => s.native)).toEqual([false, false, false]);
  // once per press: on macOS the page does not run the key (the menu event does); elsewhere only the page does
  expect(resolveShortcut(ev('j', { meta: true }), 'macos')).toBeUndefined();
  expect(resolveShortcut(ev('0', { meta: true }), 'macos')).toBeUndefined();
  expect(resolveShortcut(ev('º', { meta: true, alt: true }, 'Digit0'), 'macos')).toBeUndefined();
  expect(resolveShortcut(ev('j', { meta: true }), 'macos', false)).toBe('instruments');
  expect(resolveShortcut(ev('j', { ctrl: true }), 'linux')).toBe('instruments');
});

test('a key runs one command, and a native one is not run by the app', () => {
  expect(resolveShortcut(ev('s', { meta: true }), 'macos')).toBeUndefined();
  expect(resolveShortcut(ev('s', { ctrl: true }), 'linux')).toBe('save');
  expect(resolveShortcut(ev('r', { meta: true }), 'macos')).toBe('reload');
  expect(resolveShortcut(ev('R', { meta: true, shift: true }), 'macos')).toBe('rebuild-modules');
  expect(resolveShortcut(ev('®', { meta: true, alt: true }, 'KeyR'), 'macos')).toBe('cold-boot');
  expect(resolveShortcut(ev('j', { ctrl: true }), 'windows')).toBe('instruments');
  expect(resolveShortcut(ev('0', { ctrl: true }), 'windows')).toBe('sidebar');
  expect(resolveShortcut(ev('º', { ctrl: true, alt: true }, 'Digit0'), 'windows')).toBe('inspector');
  expect(resolveShortcut(ev('.', { meta: true }, 'Period'), 'macos')).toBe('pause');
});

test('the browser reload and zoom-reset chords are always suppressed, and are not our commands while typing', () => {
  expect(isBrowserChord(ev('r', { ctrl: true }), 'linux')).toBe(true);
  expect(isBrowserChord(ev('R', { ctrl: true, shift: true }), 'windows')).toBe(true);
  expect(isBrowserChord(ev('F5', {}), 'linux')).toBe(true);
  expect(isBrowserChord(ev('º', { ctrl: true, alt: true }, 'Digit0'), 'linux')).toBe(false);
  expect(isBrowserChord(ev('j', { ctrl: true }), 'linux')).toBe(false);
});

test('on macOS with the native menu Cmd+0 falls through to the menu: not suppressed, not resolved in the page', () => {
  expect(isBrowserChord(ev('0', { meta: true }), 'macos', true)).toBe(false);
  expect(resolveShortcut(ev('0', { meta: true }), 'macos', true)).toBeUndefined();
});

test('without the native menu the page owns Cmd/Ctrl+0: the sidebar, suppressed once', () => {
  for (const [platform, mods] of [
    ['macos', { meta: true }],
    ['windows', { ctrl: true }],
    ['linux', { ctrl: true }],
  ] as const) {
    const e = ev('0', mods);
    const nativeMenu = false;
    expect(resolveShortcut(e, platform, nativeMenu)).toBe('sidebar');
    expect(isBrowserChord(e, platform, nativeMenu)).toBe(true);
  }
});

test('no native accelerator is suppressed in the page on macOS', () => {
  const native = shortcutTable('macos', true).filter((s) => s.native);
  expect(native.length).toBeGreaterThan(0);
  for (const s of native) {
    const parts = s.accelerator.split('+');
    const key = parts[parts.length - 1]!;
    const mods = {
      meta: parts.some((p) => /^(cmd|meta|mod|cmdorctrl|command)$/i.test(p)),
      ctrl: false,
      shift: parts.some((p) => /^shift$/i.test(p)),
      alt: parts.some((p) => /^(alt|option)$/i.test(p)),
    };
    const e = ev(key, mods, /^[0-9]$/.test(key) ? `Digit${key}` : `Key${key.toUpperCase()}`);
    expect(resolveShortcut(e, 'macos', true), s.id).toBeUndefined();
    expect(isBrowserChord(e, 'macos', true), s.id).toBe(false);
  }
});
