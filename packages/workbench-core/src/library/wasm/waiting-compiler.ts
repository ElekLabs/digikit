// The compiler of an app whose toolchain may still be building in the background (`mise run wb` builds the assets while the window is open): resolved at
// the first build, not at startup, and waited for while the `compiler` asset group builds.
import type { AssetStatus } from '../../assets/asset-status.ts';
import { CompileError, type CompilerProvider, type ModuleCompiler } from '../module-compiler.ts';

export interface WaitingCompilerDeps {
  /** The compiler when the toolchain files are there, else undefined (`wasmModuleCompilerIfAvailable`). */
  resolve(): Promise<ModuleCompiler | undefined>;
  /** The app's asset status. */
  assets: Pick<AssetStatus, 'refresh' | 'settled'>;
  /** The bound of the wait (default: a timer). */
  deadline?(ms: number): { expired: Promise<void>; cancel(): void };
  /** The longest wait for the build, in ms (default 30 minutes: a cold toolchain build is slow). */
  waitMs?: number;
}

export const WAITING_NOTE = 'Waiting for the module compiler to finish building…';

function timer(ms: number): { expired: Promise<void>; cancel(): void } {
  let id: ReturnType<typeof setTimeout>;
  const expired = new Promise<void>((r) => (id = setTimeout(r, ms)));
  return { expired, cancel: () => clearTimeout(id) };
}

/** A provider that keeps the compiler once it has one; while there is none and the build runs it waits, bounded; with no build running it fails with what to run. */
export function waitingCompiler(deps: WaitingCompilerDeps): CompilerProvider {
  const { waitMs = 30 * 60_000, deadline = timer } = deps;
  let found: Promise<ModuleCompiler | undefined> | undefined;
  /** One look at a time, so that builds asked at once share one compiler; only a compiler that was found is kept. */
  const resolve = () =>
    (found ??= deps.resolve().then(
      (compiler) => {
        if (!compiler) found = undefined;
        return compiler;
      },
      (e) => {
        found = undefined;
        throw e;
      },
    ));
  return async (note) => {
    let have = await resolve();
    if (have) return have;
    let status = (await deps.assets.refresh()).compiler;
    if (status.state === 'building') {
      const limit = deadline(waitMs);
      note?.(WAITING_NOTE);
      try {
        status = await Promise.race([
          deps.assets.settled('compiler'),
          limit.expired.then(() => {
            throw new CompileError(
              `the module compiler is still building after ${Math.round(waitMs / 60_000)} minutes (see out/native/run/wb-assets.log); try again when it finishes`,
            );
          }),
        ]);
      } finally {
        limit.cancel();
      }
    }
    // the build may have ended between the two looks
    have = await resolve();
    if (have) return have;
    if (status.state === 'failed')
      throw new CompileError(
        `the module compiler failed to build (see ${status.log}): run \`mise run wb:compiler\`, then try again`,
      );
    throw new CompileError('the module compiler is not built: run `mise run wb:compiler`, then try again');
  };
}
