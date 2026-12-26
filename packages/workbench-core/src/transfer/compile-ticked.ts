// Compile on install: the library lists source modules (an imported package or a repository folder) from their manifests; the ones the user ticked are
// compiled for the connected device when they are installed, and only those. A module that does not compile is told in the Log (`compile-failed`, with the
// compiler's log) and left out; the others go on.
import { libraryModule, type LibraryModule, type TransferEvent } from '../modules/dktransfer.ts';
import type { Needs } from '../modules/fit.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import { CompileError } from '../library/module-compiler.ts';
import type { LibraryFile } from './env.ts';

export interface CompiledSelection {
  /** The library with each ticked source module replaced by its `.dkm` (one that failed stays as its uncompiled row). */
  library: LibraryModule[];
  /** The ids that did not compile. */
  failed: string[];
}

/**
 * `listed` (the rows of the scan `files`) with the modules of `ids` that are uncompiled compiled: `read(path)` of the library gives their `.dkm` (it compiles
 * for the device and keeps the build). All are asked for at once; the compiler bounds how many run. `build` is emitted for each, then `built` or
 * `compile-failed` as each ends. Anything but a `CompileError` aborts the others and is thrown once they have ended.
 */
export async function compileTicked(
  listed: LibraryModule[],
  files: LibraryFile[],
  ids: string[],
  read: (path: string, signal: AbortSignal) => Promise<Uint8Array>,
  headers: HeaderReader,
  needsOf: (file: Uint8Array) => Needs | null,
  emit: (e: TransferEvent) => void,
  signal?: AbortSignal,
): Promise<CompiledSelection> {
  signal?.throwIfAborted();
  const controller = new AbortController();
  const abort = () => controller.abort(signal!.reason);
  signal?.addEventListener('abort', abort, { once: true });
  const rows = listed.map((m) => ({
    m,
    file: m.uncompiled && ids.includes(m.id) ? files.find((f) => f.uncompiled?.id === m.id) : undefined,
  }));
  const total = rows.filter((r) => r.file).length;
  let done = 0;
  const failedIds = new Set<string>();
  let thrown: { error: unknown } | undefined;

  const compile = async (m: LibraryModule, path: string): Promise<LibraryModule> => {
    try {
      const compiled = await libraryModule(headers, await read(path, controller.signal), needsOf);
      if (!compiled) throw new CompileError(`the compiler produced no .dkm file for ${m.id}`);
      emit({ event: 'built', id: m.id, done: ++done, total });
      return compiled;
    } catch (e) {
      if (e instanceof CompileError) {
        failedIds.add(m.id);
        emit({ event: 'compile-failed', id: m.id, log: e.message, done: ++done, total });
      } else {
        thrown ??= { error: e };
        controller.abort(e);
      }
      return m;
    }
  };

  const library = await Promise.all(
    rows.map(({ m, file }) => {
      if (!file) return Promise.resolve(m);
      emit({ event: 'build', id: m.id });
      return compile(m, file.path);
    }),
  );
  signal?.removeEventListener('abort', abort);
  if (thrown) throw thrown.error;
  return { library, failed: listed.filter((m) => failedIds.has(m.id)).map((m) => m.id) };
}
