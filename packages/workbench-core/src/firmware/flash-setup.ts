// The setup after a flash from the command line (`wb flash`): what the workbench does once the flashed runtime answers, over the session of the device.
// The Provisioner (provisioner.ts) owns the order: the card files go to the version of the system package, the package is written, then the default
// modules are installed (ModuleInstaller over `installDefaults`: upload and verify each, add to the selection, one restart). This owner adds the
// confirmation of the new boot (INFO answers and every module asked for is loaded) and the compare of the boot selection with the one before the flash.
// A step that fails ends the run with its reason; nothing is retried. Card files that cannot be written after the package do not stop the defaults: the
// workbench logs it and installs them anyway, and so does this run; the result then is `ok: false` at step 'card-files' and says so.
import type { DkSession, DkInfoFull } from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import { installDefaults } from './default-modules-core.ts';
import { sessionOps } from './default-modules-session.ts';
import { updateCardFiles } from '../card/update.ts';
import { mayReplaceFiles } from './update-record.ts';
import type { SystemPackage } from '../runtime/activate-system-package.ts';
import { notLoadedText, readBootSelection, selectionLostText, type BootSelection } from '../transfer/boot-selection.ts';
import type { FirmwareRun } from './env.ts';
import { createModuleInstaller, type InstallOutcome } from './module-installer.ts';
import { provision } from './provisioner.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { InstallDeps, LibraryModule, TransferEvent } from '../modules/transfer-types.ts';

export interface FlashSetupInput {
  session: DkSession;
  device: string;
  /** The module ids to install and enable: the edition's defaults and what the caller added. */
  ids: string[];
  /** The built modules, and the services and port files they are installed with (`loadHostLibrary`, `hostInstallDeps`). */
  modules: LibraryModule[];
  deps: InstallDeps;
  reader: HeaderReader;
  /** The package the flash did not write (`patchkit-tools flash --package-out`); absent for an image with no runtime to give one to. */
  systemPackage?: SystemPackage;
  /** The boot selection before the flash, when it could be read. */
  before?: BootSelection;
  /** Longer waits for a target that boots slowly (the emulator on a busy host). */
  limits?: { bootTimeoutMs?: number; loadedTimeoutMs?: number };
  emit?: (e: TransferEvent) => void;
  log?: (entry: FirmwareRun) => void;
  progress?: (text: string) => void;
  signal?: AbortSignal;
}

export type FlashSetupResult =
  | {
      ok: true;
      info: DkInfoFull;
      defaults: InstallOutcome;
      /** The module, service and port files written by the card file step. */
      written: string[];
      loaded: string[];
      /** What the card file step did, and the entries that are no longer selected. */
      lines: string[];
      /** The modules asked for that are loaded, `digikit/debug` first when it was asked for. */
      confirmed: string[];
    }
  | { ok: false; step: 'setup' | 'card-files' | 'defaults' | 'confirm'; message: string };

export async function setupAfterFlash(input: FlashSetupInput): Promise<FlashSetupResult> {
  const { session, device, ids, modules, deps, reader, limits, signal } = input;
  const emit = input.emit ?? (() => {});
  let cardError: string | undefined;
  const written: string[] = [];
  const pkg = input.systemPackage;
  const log = (entry: FirmwareRun) => input.log?.(entry);
  const installer = createModuleInstaller({
    ticked: () => ids,
    log,
    install: (_where, _device, want, progress, opts) =>
      installDefaults(
        sessionOps(
          session,
          reader,
          async (wanted, onEvent) => {
            const failed = wanted.filter((id) => !modules.some((m) => m.id === id));
            for (const id of failed)
              onEvent({
                event: 'compile-failed',
                id,
                log: `the library has no ${id}.dkm for ${device} (build it: nx run ${id}:pack, then pass its folder with --library)`,
              });
            return { library: modules, failed };
          },
          { ...deps, mayReplace: mayReplaceFiles(session) },
          limits,
        ),
        want,
        progress,
        opts,
      ),
  });
  try {
    const identity = pkg && { device, imageId: (await session.info()).image_id };
    const { defaults, cardLines } = await provision(
      {
        check: () => signal?.throwIfAborted(),
        signal,
        progress: (_fraction, text) => input.progress?.(text),
        session: async () => session,
        updateCardFiles: async (brought, _progress, restart) => {
          try {
            const result = await updateCardFiles({
              session,
              reader,
              load: async () => ({ library: modules, failed: [], deps }),
              mayReplace: mayReplaceFiles(session),
              brought,
              restart,
              check: () => signal?.throwIfAborted(),
              emit,
            });
            written.push(...result.written);
            return result;
          } catch (e) {
            // with nothing brought the run goes on, and says so at the end
            if (!brought) cardError = errorText(e);
            throw e;
          }
        },
        log,
      },
      installer,
      {
        device,
        where: 'device',
        ...(pkg && { systemPackage: { read: async () => pkg, identity: identity! } }),
        defaults: true,
        install: { signal, page: false },
      },
    );
    if (defaults.kind === 'failed') return { ok: false, step: 'defaults', message: defaults.message };
    const info = await session.info();
    const loaded = (await session.modules()).map((m) => m.name);
    const missing = ids.filter((id) => !loaded.includes(id));
    // a selection that could not be written is why: the result says so, and the update itself is done
    const warnings = defaults.kind === 'done' ? defaults.warnings : [];
    if (missing.length && !warnings.length)
      return { ok: false, step: 'confirm', message: `not loaded after the restart: ${missing.join(', ')}` };
    const confirmed = ids
      .filter((id) => loaded.includes(id))
      .toSorted((a, b) => Number(b === 'digikit/debug') - Number(a === 'digikit/debug'));
    if (cardError !== undefined)
      return {
        ok: false,
        step: 'card-files',
        message: `the card files were not updated (${cardError}); the default modules were installed and the device restarted anyway`,
      };
    const lost = input.before && selectionLostText(input.before, await readBootSelection(session));
    const failed = notLoadedText(await session.loadStates());
    const lines = [...cardLines, ...warnings, ...[failed, lost].filter((l) => l !== undefined)];
    return { ok: true, info, defaults, written, loaded, confirmed, lines };
  } catch (e) {
    return { ok: false, step: 'setup', message: errorText(e) };
  }
}
