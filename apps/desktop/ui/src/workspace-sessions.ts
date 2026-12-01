// The one owner of what the app remembers about its workspace sessions: the recent list, the pointer to the last session and the unsaved slot
// (a session folder the host keeps; a new firmware replaces it). Nothing else reads or writes these keys.
import { createSignal } from 'solid-js';
import type { SavedSession, SessionHost } from '@digi/workbench-core/host/session.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';

const RECENTS = 'digikit.sessions.recent';
const LAST = 'digikit.sessions.last';
const MAX_RECENT = 8;

export type RecentSession = { root: string; name: string };

function readRecent(storage: KeyValue): RecentSession[] {
  try {
    const items: unknown = JSON.parse(storage.get(RECENTS) ?? '[]');
    return Array.isArray(items) ? items.filter((v) => typeof v?.root === 'string' && typeof v?.name === 'string') : [];
  } catch {
    return [];
  }
}

export function createWorkspaceSessions(options: { storage: KeyValue; host: Pick<SessionHost, 'open' | 'slotRoot'> }) {
  const { storage, host } = options;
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
    /** A session is the current one: it is the last session, and (unless it is the unsaved slot) the newest recent. */
    note(session: SavedSession) {
      const { root, document } = session;
      storage.set(LAST, root);
      if (isSlot(root)) return;
      const updated = [{ root, name: document.name }, ...recent().filter((r) => r.root !== root)].slice(0, MAX_RECENT);
      setRecent(updated);
      storage.set(RECENTS, JSON.stringify(updated));
    },
    /** No session is current (Close): the next start has no last session. */
    clearLast() {
      storage.remove(LAST);
    },
    /** The last session, read from its folder; a folder that is gone is forgotten. */
    async loadLast(): Promise<SavedSession | undefined> {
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

export type WorkspaceSessions = ReturnType<typeof createWorkspaceSessions>;
