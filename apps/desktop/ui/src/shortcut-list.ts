// The read-only list of Settings › Keyboard Shortcuts: the shortcut table, grouped, with the command labels and the keys as the platform writes them.
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { labelOf, specOf, type CommandGroup } from './commands/command-table';
import { shortcutTable, type ShortcutId } from './commands/shortcuts';

export interface ShortcutRow {
  id: ShortcutId;
  label: string;
  keys: string;
}

export interface ShortcutGroup {
  title: string;
  rows: ShortcutRow[];
}

const TITLES: Record<CommandGroup, string> = { workspace: 'Workspace', run: 'Emulator', pane: 'View', view: 'View' };

/** Every command with a key once, in the order of the tables. */
export function shortcutGroups(platform: Platform): ShortcutGroup[] {
  const groups: ShortcutGroup[] = [...new Set(Object.values(TITLES))].map((title) => ({ title, rows: [] }));
  for (const { id, accelerator } of shortcutTable(platform)) {
    groups
      .find((g) => g.title === TITLES[specOf(id).group])
      ?.rows.push({
        id,
        label: labelOf(id),
        keys: formatShortcut(accelerator, platform),
      });
  }
  return groups.filter((g) => g.rows.length > 0);
}
