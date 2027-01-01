// The ModuleInstaller: the one owner of "install and enable the ticked default modules on a runtime that is up". The host supplies the ops
// (`FirmwareEnv.defaultModules.install`: the session, the library, the upload and the restart); this owner turns a run into an outcome, logs it,
// and keeps the Firmware page's `postRun` state. Callers (the Provisioner) own when it runs; the ticked list is the user's choice over the edition's list.
import { createSignal } from 'solid-js';
import { isCancelled } from '../modules/backend.ts';
import { DefaultModuleError, installsDefaults, type DefaultProgress } from './default-modules-core.ts';
import type { FirmwareEnv } from './env.ts';
import { errorText } from '@digi/error-text';

/** The run of the default modules after a flash, as the Firmware page shows it. */
export type PostRun =
  | { kind: 'idle' }
  | { kind: 'working'; text: string; done: number; total: number }
  | { kind: 'done'; lines: string[] }
  | { kind: 'failed'; message: string };

/** What one run came to; `run` does not throw. */
export type InstallOutcome =
  | { kind: 'skipped' }
  | { kind: 'done'; ids: string[]; lines: string[]; warnings: string[] }
  | { kind: 'cancelled' }
  | { kind: 'failed'; moduleId?: string; message: string };

export interface InstallOptions {
  where?: 'device' | 'emulator';
  progress?: (p: DefaultProgress) => void;
  signal?: AbortSignal;
  stillBooting?: () => boolean | Promise<boolean>;
  /** Files on the card were replaced before this run: restart once, also when every module is there already. */
  replaced?: boolean;
  /** Show the run on the Firmware page (`postRun`); false for a boot that is not a flash (its wording says the flash is done). */
  page?: boolean;
}

export interface ModuleInstallerPorts {
  /** The ids ticked for the device (the edition's list less the user's unticked ones). */
  ticked(device: string): string[];
  /** The host's install; absent where the app installs no modules (the site). */
  install: NonNullable<FirmwareEnv['defaultModules']>['install'] | undefined;
  log: (entry: { level: 'info' | 'error'; text: string; detail?: string }) => void;
}

export function createModuleInstaller({ ticked, install, log }: ModuleInstallerPorts) {
  const [postRun, setPostRun] = createSignal<PostRun>({ kind: 'idle' });
  const postWorking = (): boolean => postRun().kind === 'working';

  /**
   * Install and enable the ticked modules of `device`. One run, no question: a failed module is named in the outcome and the flash or boot
   * before it stays done. Skipped where the app has no install or nothing is ticked.
   */
  async function run(device: string, opts: InstallOptions = {}): Promise<InstallOutcome> {
    const ids = ticked(device);
    if (!install || !installsDefaults(ids)) return { kind: 'skipped' };
    const { where = 'device', progress: onProgress, signal, stillBooting, replaced, page = true } = opts;
    const show = (state: PostRun) => {
      if (page) setPostRun(state);
    };
    const progress = (p: DefaultProgress) => {
      show({ kind: 'working', ...p });
      onProgress?.(p);
    };
    progress({ text: 'Starting the default modules', done: 0, total: ids.length + 2 });
    log({ level: 'info', text: `default modules for ${device}: ${ids.join(', ')}` });
    const warnings: string[] = [];
    const warn = (text: string) => {
      warnings.push(text);
      log({ level: 'error', text });
    };
    try {
      const lines = await install(where, device, ids, progress, { signal, stillBooting, replaced, warn });
      show({ kind: 'done', lines });
      log({ level: 'info', text: 'default modules installed', detail: lines.join('\n') });
      return { kind: 'done', ids, lines, warnings };
    } catch (e) {
      if (isCancelled(e) || isCancelled((e as { cause?: unknown })?.cause)) {
        show({ kind: 'idle' });
        log({ level: 'info', text: 'default modules cancelled' });
        return { kind: 'cancelled' };
      }
      const named = e instanceof DefaultModuleError;
      show({
        kind: 'failed',
        message: named
          ? `Default module ${e.message}. The firmware flash is done; install it on the Transfer page.`
          : `Default modules: ${errorText(e)}. The firmware flash is done.`,
      });
      log({
        level: 'error',
        text: named ? `default module ${e.message} failed` : `default modules failed: ${errorText(e)}`,
      });
      return { kind: 'failed', ...(named ? { moduleId: e.id } : {}), message: errorText(e) };
    }
  }

  const resetPostRun = (): void => {
    if (!postWorking()) setPostRun({ kind: 'idle' });
  };

  return { postRun, postWorking, resetPostRun, run, ticked };
}
export type ModuleInstaller = ReturnType<typeof createModuleInstaller>;
