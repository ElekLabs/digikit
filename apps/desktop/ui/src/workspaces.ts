// The one owner of what the app remembers about its workspaces: the recent list, the pointer to the last workspace and the unsaved slot
// (a workspace folder the host keeps; a new firmware replaces it). Nothing else reads or writes these keys.
import { createSignal } from 'solid-js';
import type { SavedWorkspace, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';

const RECENTS = 'digikit.workspaces.recent';
const LAST = 'digikit.workspaces.last';
const MAX_RECENT = 8;
/** The keys of the older name: moved to the new ones once, when the owner is made. */
const LEGACY_KEYS: [from: string, to: string][] = [
  ['digikit.sessions.recent', RECENTS],
  ['digikit.sessions.last', LAST],
];

function migrateKeys(storage: KeyValue) {
  for (const [from, to] of LEGACY_KEYS) {
    const value = storage.get(from);
    if (value === null) continue;
    if (storage.get(to) === null) storage.set(to, value);
    storage.remove(from);
  }
}

/** `device` is the firmware's device id, absent in an entry written before it was kept. */
export type RecentWorkspace = { root: string; name: string; device?: string };

function readRecent(storage: KeyValue): RecentWorkspace[] {
  try {
    const items: unknown = JSON.parse(storage.get(RECENTS) ?? '[]');
    return Array.isArray(items) ? items.filter((v) => typeof v?.root === 'string' && typeof v?.name === 'string') : [];
  } catch {
    return [];
  }
}

export function createWorkspaces(options: { storage: KeyValue; host: Pick<WorkspaceHost, 'open' | 'slotRoot'> }) {
  const { storage, host } = options;
  migrateKeys(storage);
  const [recent, setRecent] = createSignal(readRecent(storage));
  let slot: string | undefined;
  /** Settles once the slot's folder is known (`isSlot` answers after it). */
  const ready = host.slotRoot().then(
    (root) => void (slot = root),
    () => {},
  );

  const isSlot = (root: string) => root === slot;

  return {
    recent,
    ready,
    isSlot,
    /** The folder of the unsaved slot, once known. */
    slotRoot: () => slot,
    /** A workspace is the current one: it is the last workspace, and (unless it is the unsaved slot) the newest recent. */
    note(workspace: SavedWorkspace) {
      const { root, document } = workspace;
      storage.set(LAST, root);
      if (isSlot(root)) return;
      const updated = [
        { root, name: document.name, device: document.device },
        ...recent().filter((r) => r.root !== root),
      ].slice(0, MAX_RECENT);
      setRecent(updated);
      storage.set(RECENTS, JSON.stringify(updated));
    },
    /** No workspace is current (Close): the next start has no last workspace. */
    clearLast() {
      storage.remove(LAST);
    },
    /** The last workspace, read from its folder; a folder that is gone is forgotten. */
    async loadLast(): Promise<SavedWorkspace | undefined> {
      await ready;
      const root = storage.get(LAST);
      if (!root) return undefined;
      try {
        return await host.open(root);
      } catch {
        storage.remove(LAST);
        return undefined;
      }
    },
  };
}

export type Workspaces = ReturnType<typeof createWorkspaces>;
