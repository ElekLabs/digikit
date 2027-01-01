// The default modules over a protocol session (the operations `installDefaults` of default-modules-core.ts runs): the library built for the device, the Transfer
// pane's upload and restart, INFO's wait for the runtime. The one implementation for the desktop app (apps/desktop/ui/src/modules/default-modules.ts) and
// the command line (`wb flash`, flash-setup.ts).
import type { ProviderDeps } from '../card/providers.ts';
import { DkError, type DkSession } from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import { DefaultModuleError, type DefaultOps } from './default-modules-core.ts';
import { install, restartDevice, type LibraryModule, type TransferEvent } from '../modules/dktransfer.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { refusedText } from '../modules/install-plan.ts';
import { conflictText } from '../card/placement.ts';
import { addToSelection } from '../transfer/boot-selection.ts';
import { compilingAfter, compilingText, type Compiling } from '../transfer/transfer-core.ts';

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
  let compiling: Compiling | undefined;
  const got = await compile(ids, (e) => {
    if (e.event === 'compile-failed') failures[String(e.id)] = String(e.log);
    compiling = compilingAfter(compiling, e);
    const text = compilingText(compiling);
    if (text) progress(text);
  });
  for (const id of got.failed) failures[id] ??= 'see the Log';
  return { library: got.library, failures };
}

/** The operations of the install run over a session; `compile` gives the library with the modules built for the device (cached or compiled); with `deps` each module comes with the services it needs. */
export function sessionOps(
  s: DkSession,
  headers: HeaderReader,
  compile: CompileLibrary,
  deps?: ProviderDeps,
  /** Longer waits for a target that boots slowly (the emulator on a busy host). */
  limits: { bootTimeoutMs?: number; loadedTimeoutMs?: number } = {},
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
    async install(ids, next) {
      const r = await install(
        s,
        headers,
        ids,
        library,
        (e) => {
          if (e.event === 'upload' && e.kind !== 'service') next(String(e.id));
        },
        deps,
      );
      if (r.refused?.length) throw new DefaultModuleError(r.refused[0]!.module, refusedText(r.refused[0]!));
      if (r.conflicts) throw new DefaultModuleError(r.conflicts[0]!.id, conflictText(r.conflicts));
      return r.uploaded;
    },
    loaded: async () => (await s.modules()).map((m) => m.name),
    async addToSelection(paths) {
      const added = await addToSelection(
        s,
        paths,
        library.flatMap((m) => m.path ?? []),
      );
      return added.kind === 'blocked' ? added.reason : undefined;
    },
    async restart(opts) {
      return (await restartDevice(s, undefined, { ...limits, ...opts })).loaded;
    },
  };
}

/** Ask INFO until the runtime answers (a booting emulator or a device that just flashed does not yet). */
export async function waitForRuntime(
  s: Pick<DkSession, 'info'>,
  limits = { ms: 60_000, everyMs: 1000 },
  sleep: (ms: number) => Promise<void> = (ms) => new Promise((r) => setTimeout(r, ms)),
  now: () => number = Date.now,
): Promise<void> {
  const end = now() + limits.ms;
  let last = 'no answer';
  for (;;) {
    try {
      const info = await s.info(true);
      if (info.runtime >= 4) return;
      last = 'the firmware answers but has no digikit runtime';
    } catch (e) {
      if (e instanceof DkError && e.kind === 'cancelled') throw e;
      last = errorText(e);
    }
    if (now() >= end)
      throw new Error(`the runtime does not answer INFO within ${Math.round(limits.ms / 1000)} s (${last})`);
    await sleep(limits.everyMs);
  }
}
