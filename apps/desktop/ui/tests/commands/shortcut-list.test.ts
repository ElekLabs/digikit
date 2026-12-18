import { expect, test } from 'vitest';
import { shortcutGroups } from '../../src/commands/shortcut-list';
import { shortcutTable } from '../../src/commands/shortcuts';

test('every keyed command is listed once, in its group, with the keys of the platform', () => {
  for (const platform of ['macos', 'windows', 'linux'] as const) {
    const rows = shortcutGroups(platform).flatMap((g) => g.rows);
    expect(rows.map((r) => r.id).toSorted()).toEqual(
      shortcutTable(platform)
        .map((s) => s.id)
        .toSorted(),
    );
  }
  const names = (platform: 'macos' | 'linux') =>
    Object.fromEntries(shortcutGroups(platform).map((g) => [g.title, g.rows.map((r) => r.label)]));
  expect(names('macos')).toEqual({
    Workspace: ['New Workspace…', 'Open…', 'Save', 'Save As…'],
    Emulator: ['Reload', 'Cold Boot', 'Rebuild Modules', 'Pause/Run'],
    View: ['Sidebar', 'Instruments', 'Inspector'],
  });
  const keys = (platform: 'macos' | 'linux') =>
    Object.fromEntries(shortcutGroups(platform).flatMap((g) => g.rows.map((r) => [r.id, r.keys])));
  expect(keys('macos')).toMatchObject({ 'save-as': '⇧⌘S', inspector: '⌥⌘0', instruments: '⌘J' });
  expect(keys('linux')).toMatchObject({
    'save-as': 'Ctrl+Shift+S',
    inspector: 'Ctrl+Alt+0',
    'cold-boot': 'Ctrl+Alt+R',
  });
});
