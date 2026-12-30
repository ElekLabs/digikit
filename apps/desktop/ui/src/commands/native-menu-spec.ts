// The native menu (macOS) as data: the items of `menuLayout` with the state the router says of each, and the Open Recent submenu from the
// recent list. The host draws it and knows no command (src-tauri/src/native_menu.rs); a click comes back as the command id and argument.
import type { NativeMenuEntry, NativeMenuSpec } from '@digi/workbench-core/host/workspace.ts';
import type { RecentWorkspace } from '../workspace/workspaces';
import type { CommandRouter } from './command-router';
import { labelOf, openRecent, specOf, type CommandId } from './command-table';

/** Where the native menu carries commands: in order, with the Open Recent submenu and separators. The rest are in the page. */
export const menuLayout = {
  File: ['new', 'open', 'recent', '-', 'save', 'save-as', 'rename', 'close', '-'],
  View: ['sidebar', 'instruments', 'inspector', 'midi-controller', '-', 'use-layout-default', 'reset-layout', '-'],
} as const satisfies Record<string, readonly (CommandId | 'recent' | '-')[]>;

/** The commands the native menu owns on macOS: the page does not handle their keys there. */
export const nativeIds: ReadonlySet<string> = new Set(Object.values(menuLayout).flat());

export function nativeMenuSpec(
  router: Pick<CommandRouter, 'state'>,
  recent: readonly Pick<RecentWorkspace, 'name' | 'root'>[],
): NativeMenuSpec {
  /** A recent entry (`arg`) has no accelerator: Open's key opens the picker. */
  const item = (id: CommandId, arg?: string, label: string = labelOf(id)): NativeMenuEntry => {
    const { enabled, checked } = router.state(id, arg);
    const { accelerator } = specOf(id);
    return {
      kind: 'item',
      id,
      ...(arg !== undefined && { arg }),
      label,
      ...(accelerator && arg === undefined && { accelerator }),
      enabled,
      ...(checked !== undefined && { checked }),
    };
  };
  const recents = (): NativeMenuEntry => ({
    kind: 'submenu',
    label: openRecent.label,
    enabled: true,
    items: recent.length
      ? recent.map((entry) => item('open', entry.root, entry.name))
      : [{ kind: 'item', id: '', label: openRecent.empty, enabled: false }],
  });
  const entry = (slot: CommandId | 'recent' | '-'): NativeMenuEntry =>
    slot === '-' ? { kind: 'separator' } : slot === 'recent' ? recents() : item(slot);
  return { menus: Object.entries(menuLayout).map(([title, slots]) => ({ title, items: slots.map(entry) })) };
}
