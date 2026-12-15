// The desktop side of the default modules (packages/workbench-core/src/firmware/default-modules-core.ts): the install over the protocol session of the flashed
// device or of the emulator, with the built .dkm of the library folder (`out/modules/<device>`). The Transfer pane's calls do the upload and the
// restart; the list is in default-modules-data.ts.
import type { DkSession } from '@digi/dk-session';
import {
  installDefaults,
  type DefaultOps,
  type DefaultProgress,
} from '@digi/workbench-core/firmware/default-modules-core.ts';
import type { Edition } from '@digi/workbench-core/edition/edition.ts';
import type { FirmwareEnv } from '@digi/workbench-core/firmware/env.ts';
import {
  install,
  restartDevice,
  type InstallDeps,
  type LibraryModule,
  type TransferEvent,
} from '@digi/workbench-core/modules/dktransfer.ts';
import type { HeaderReader } from '@digi/workbench-core/modules/header-reader.ts';
import { refusedText } from '@digi/workbench-core/modules/install-plan.ts';
import type { TransferApp } from '@digi/workbench-core/transfer/app.ts';
import { entries, waitForRuntime } from './default-modules-data';

/** What `build` gets of the library: the one compile step of Transfer's Install (`TransferApp.loadCompiled`). */
export type CompileLibrary = (
  ids: string[],
  onEvent: (e: TransferEvent) => void,
) => Promise<{ library: LibraryModule[]; failed: string[] }>;

/** Build `ids` through `compile` (one build step for an install and for a card plan): the library with them built, and the reason for each module that did not build. */
export async function buildLibrary(
  compile: CompileLibrary,
  ids: string[],
  progress: (text: string) => void,
): Promise<{ library: LibraryModule[]; failures: Record<string, string> }> {
  const failures: Record<string, string> = {};
  const got = await compile(ids, (e) => {
    if (e.event === 'build') progress(`Building ${String(e.id)}`);
    else if (e.event === 'compile-failed') failures[String(e.id)] = String(e.log);
  });
  for (const id of got.failed) failures[id] ??= 'see the Log';
  return { library: got.library, failures };
}

/** The operations of the install run over a session; `compile` gives the library with the modules built for the device (cached or compiled); with `deps` each module comes with the services it needs. */
export function sessionOps(
  s: DkSession,
  headers: HeaderReader,
  compile: CompileLibrary,
  deps?: InstallDeps,
): DefaultOps {
  let library: LibraryModule[] = [];
  return {
    async build(ids, progress) {
      const built = await buildLibrary(compile, ids, progress);
      library = built.library;
      return built.failures;
    },
    pathOf: (id) => library.find((m) => m.id === id)?.path,
    waitForRuntime: () => waitForRuntime(s),
    async upload(id) {
      const r = await install(s, headers, [id], library, undefined, deps);
      if (r.refused?.length) throw new Error(refusedText(r.refused[0]!));
      return r.uploaded.includes(id) ? 'uploaded' : 'same';
    },
    loaded: async () => (await s.modules()).map((m) => m.name),
    select: (paths) => s.select(paths),
    async restart(opts) {
      return (await restartDevice(s, undefined, opts)).loaded;
    },
  };
}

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
