// The desktop side of the default modules (packages/workbench-core/src/firmware/default-modules-core.ts): the install over the protocol session of the flashed
// device or of the emulator, with the built .dkm of the library folder (`out/modules/<device>`). The operations over a session are
// packages/workbench-core/src/firmware/default-modules-session.ts; the list is in default-modules-data.ts.
import { installDefaults, type DefaultProgress } from '@digi/workbench-core/firmware/default-modules-core.ts';
import { sessionOps } from '@digi/workbench-core/firmware/default-modules-session.ts';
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
      const { target, connection, loadCompiled, installDeps, headers } = app();
      // after a flash the device re-enumerated: the port handle may be the one before the restart
      if (where === 'device') await target.reconnect();
      const s = await (where === 'emulator' ? target.emulatorSession() : target.session());
      const deps = await installDeps(device);
      const reader = await headers();
      return connection.asked(() =>
        installDefaults(
          sessionOps(s, reader, (want, emit) => loadCompiled(device, want, emit), deps),
          ids,
          progress,
          opts,
        ),
      );
    },
  };
}
