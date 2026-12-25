// The library read of the Transfer page: at most one scan per device at a time, shared by its callers. Only the wanted device's (the latest one asked
// for) state and result are published. Scans that belong to jobs are not made here: a job that changed the library calls `invalidate` at its end.
import { createSignal } from 'solid-js';
import type { LibraryListing } from '../modules/build-view.ts';

/** The read of the wanted device; `listing` is its last good one, which stays while it is read again or after a failure. */
export type LibraryState =
  | { state: 'reading'; device: string; listing?: LibraryListing }
  | { state: 'ready'; device: string; listing: LibraryListing }
  | { state: 'failed'; device: string; error: string; listing?: LibraryListing };

export interface LibraryReaderDeps {
  scan(device: string): Promise<LibraryListing>;
  /** A listing of the wanted device arrived. */
  publish(listing: LibraryListing): void;
  /** False while the library is not read at all (the page shows another mode). */
  enabled?(): boolean;
}

interface Scan {
  /** The library changed while the scan ran: one more follows it. */
  stale: boolean;
  done: Promise<void>;
}

export function createLibraryReader({ scan, publish, enabled = () => true }: LibraryReaderDeps) {
  const [state, setState] = createSignal<LibraryState>();
  const scans = new Map<string, Scan>();
  const good = new Map<string, LibraryListing>();
  let wanted: string | undefined;

  const reading = (device: string): LibraryState => {
    const listing = good.get(device);
    return { state: 'reading', device, ...(listing && { listing }) };
  };

  async function run(device: string, current: Scan): Promise<void> {
    const isStale = (): boolean => current.stale;
    try {
      do {
        current.stale = false;
        let end: LibraryState;
        try {
          const listing = await scan(device);
          good.set(device, listing);
          if (device === wanted) publish(listing);
          end = { state: 'ready', device, listing };
        } catch (e) {
          const listing = good.get(device);
          const error = e instanceof Error ? e.message : String(e);
          end = { state: 'failed', device, error, ...(listing && { listing }) };
        }
        if (device === wanted) setState(isStale() ? reading(device) : end);
      } while (isStale() && device === wanted);
    } finally {
      scans.delete(device);
    }
  }

  /** Read the library of `device`, which becomes the wanted one; a scan of it that runs is shared. */
  function read(device: string): Promise<void> {
    if (!enabled()) return Promise.resolve();
    wanted = device;
    setState(reading(device));
    const running = scans.get(device);
    if (running) return running.done;
    const next: Scan = { stale: false, done: Promise.resolve() };
    scans.set(device, next);
    next.done = run(device, next);
    return next.done;
  }

  /** The library may have changed: one more read follows the one that runs, else the wanted device is read again. */
  function invalidate(): Promise<void> {
    for (const s of scans.values()) s.stale = true;
    if (wanted === undefined) return Promise.resolve();
    return scans.get(wanted)?.done ?? read(wanted);
  }

  return { state, read, invalidate };
}
export type LibraryReader = ReturnType<typeof createLibraryReader>;
