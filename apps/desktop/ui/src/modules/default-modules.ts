// The desktop side of the default modules (packages/workbench-core/src/firmware/default-modules-core.ts): the install over the protocol session of the flashed
// device or of the emulator, with the built .dkm of the library folder (`out/modules/<device>`). The operations over a session are
// packages/workbench-core/src/firmware/default-modules-session.ts; the list is in default-modules-data.ts.
import { installDefaults, type DefaultProgress } from '@digi/workbench-core/firmware/default-modules-core.ts';
import { sessionOps } from '@digi/workbench-core/firmware/default-modules-session.ts';
import { mayReplaceFiles } from '@digi/workbench-core/firmware/update-record.ts';
import type { Edition } from '@digi/workbench-core/edition/edition.ts';
import type { FirmwareEnv } from '@digi/workbench-core/firmware/env.ts';
import type { TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { entries } from './default-modules-data';

/** The default modules of the desktop app (the edition's list) over the session of the flashed device or of the emulator (`app` is the app that owns the sessions). */
export function createDesktopDefaultModules(
  app: () => TransferApp,
  edition: Edition,
): NonNullable<FirmwareEnv['defaultModules']> {
  return {
    entries: (device) => entries(edition, device),
    async install(where, device, ids, progress: (p: DefaultProgress) => void, opts) {
      const { target, connection, loadCompiled, installDeps, headers, libraryReader } = app();
      /** A wait of the compile (for the compiler build) is this run's progress text, which its job shows. */
      const note = (text: string) => progress({ text, done: 0, total: ids.length + 2 });
      // after a flash the device re-enumerated: the port handle may be the one before the restart
      if (where === 'device') await target.reconnect();
      const s = await (where === 'emulator' ? target.emulatorSession() : target.session());
      const deps = await installDeps(device);
      const reader = await headers();
      try {
        return await connection.asked(() =>
          installDefaults(
            sessionOps(
              s,
              reader,
              (want, emit) => loadCompiled(device, want, emit, note),
              deps && { ...deps, mayReplace: mayReplaceFiles(s) },
            ),
            ids,
            progress,
            opts,
          ),
        );
      } finally {
        // the compiles changed what the library lists
        void libraryReader.invalidate();
      }
    },
  };
}
