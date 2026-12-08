// The firmware file the emulator loads: its path and timestamp, the picker, and the watcher that notices a change. The watcher only reads and
// reports (`poll` answers whether the file changed); what a change means is the session's (`sourceChanged`).
import { createSignal } from 'solid-js';
import type { EmuSource, Host } from '@digi/workbench-core/host/host.ts';

export function createFirmwareSource(options: {
  emu: Pick<Host['emu'], 'pickSyx' | 'sourceInfo'>;
  stopped(): boolean;
  /** A boot owns the source file and its timestamp from its first step to its end: the watcher reads and reports nothing meanwhile. */
  bootOwnsSource(): boolean;
}) {
  const { emu } = options;
  const [source, setSource] = createSignal<EmuSource>();
  const [watching, setWatching] = createSignal(true);
  let lastModified: number | undefined;
  return {
    source,
    watching,
    toggleWatching() {
      if (!options.stopped()) setWatching((on) => !on);
    },
    /** A load has read the file: it is the source now, and its timestamp is the one a change is measured from. */
    loaded(file: EmuSource | null) {
      setSource(file ?? undefined);
      lastModified = file?.modified_ms;
    },
    clear: () => setSource(undefined),
    /** The source file as it is now: whether it changed since the last read. */
    async poll(): Promise<boolean> {
      if (options.stopped() || options.bootOwnsSource()) return false;
      try {
        const file = await emu.sourceInfo();
        // a boot that started while the read was out has set the source and the timestamp itself
        if (options.stopped() || options.bootOwnsSource()) return false;
        setSource(file ?? undefined);
        if (!file) return false;
        const changed = lastModified !== undefined && file.modified_ms !== lastModified;
        lastModified = file.modified_ms;
        return changed;
      } catch {
        /* the file may be mid-write; the next poll sees it */
        return false;
      }
    },
    /** The native picker, starting at the current file: the path chosen, or none. */
    async pick(): Promise<string | null> {
      if (options.stopped()) return null;
      try {
        return await emu.pickSyx(source()?.path ?? null);
      } catch (error) {
        if (!options.stopped()) throw error;
        return null;
      }
    },
  };
}

export type FirmwareSource = ReturnType<typeof createFirmwareSource>;
