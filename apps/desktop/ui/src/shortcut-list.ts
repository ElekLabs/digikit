// The read-only list of Settings › Keyboard Shortcuts: the shortcut table, grouped, with the command labels and the keys as the platform writes them.
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { appCommands, runCommands, shortcutTable, type ShortcutId } from './shortcuts';
import { workspaceCommands } from './workspace-commands';

export interface ShortcutRow {
  id: ShortcutId;
  label: string;
  keys: string;
}

export interface ShortcutGroup {
  title: string;
  rows: ShortcutRow[];
}

const labels: Record<string, string> = Object.fromEntries(
  Object.entries({ ...workspaceCommands, ...appCommands }).map(([id, spec]) => [id, spec.label]),
);

const groupOf = (id: ShortcutId) =>
  Object.hasOwn(workspaceCommands, id) ? 'Workspace' : Object.hasOwn(runCommands, id) ? 'Emulator' : 'View';

/** Every command with a key once, in the order of the tables. */
export function shortcutGroups(platform: Platform): ShortcutGroup[] {
  const groups: ShortcutGroup[] = ['Workspace', 'Emulator', 'View'].map((title) => ({ title, rows: [] }));
  for (const { id, accelerator } of shortcutTable(platform)) {
    groups
      .find((g) => g.title === groupOf(id))
      ?.rows.push({
        id,
        label: labels[id],
        keys: formatShortcut(accelerator, platform),
      });
  }
  return groups.filter((g) => g.rows.length > 0);
}
