// The Provisioner: the one post-boot step after a runtime is up, whichever route got it there (a flash of the device or of the emulator, or
// the workbench's direct boot). The order: the card files go to the version of the system package (card-update.ts), then the package is written, then
// the default modules are installed (ModuleInstaller). Where the package needs no restart, the services on the card are refreshed instead.
// The callers keep their routes and their wording; this owns the order and the skips. A card file, system package or target failure throws (nothing
// after it runs, and the package stays as it was); a service refresh or module failure is logged and reflected in the result, never thrown.
import { bootProgress, type EmuStatus } from '@digi/dk-session';
import { activateSystemPackage, type SystemPackage } from '../runtime/activate-system-package.ts';
import type { FirmwareRun } from './env.ts';
import type { InstallOutcome, InstallOptions, ModuleInstaller } from './module-installer.ts';
import { errorText } from '@digi/error-text';

/** The card files are not at the package's version, so the package was not written. The message says how to go on. */
export class CardFilesError extends Error {
  constructor(cause: unknown) {
    super(
      `Card files not updated: ${errorText(cause).replace(/\.$/, '')}. Open Transfer and press Install System Package.`,
      { cause },
    );
    this.name = 'CardFilesError';
  }
}

/** What the Provisioner needs of the runtime that is up: its session, the card's files, the log and the progress line. */
export interface ProvisionTarget {
  /** Throws when the target is not the one the run began on. */
  check(): void;
  signal?: AbortSignal;
  progress(fraction: number | undefined, text: string): void;
  /** The session the system package is written over. */
  session(): Promise<Parameters<typeof activateSystemPackage>[0]>;
  /**
   * The card files to the version of `pkg`, before it is written (`updateCardFiles`). Runs only when the package restart is due. Answers the lines
   * of the result.
   */
  updateCardFiles(pkg: SystemPackage, progress: ProvisionTarget['progress']): Promise<string[]>;
  /** Capture independent restart evidence before the guest RESTART of the package. */
  beforeRestart?: () => Promise<() => Promise<void>>;
  /** The emulator controller's `status`: the package restart waits on while it shows a boot moving (`bootProgress`) instead of timing out. */
  controllerStatus?: () => Promise<EmuStatus>;
  /** Replace the services the modules on the card need; resolves with the replaced files. */
  refreshServices(signal?: AbortSignal): Promise<string[]>;
  log(entry: FirmwareRun): void;
  /** Wraps the package step where the app shows it as a job of its own (the workbench boot); the default runs it directly. */
  packageStep?: <T>(run: (progress: (fraction: number | undefined, text: string) => void) => Promise<T>) => Promise<T>;
}

export interface ProvisionPlan {
  device: string;
  where: 'device' | 'emulator';
  /** Absent: no system package step (the app has none, or the image is pinned). */
  systemPackage?: {
    read(): Promise<SystemPackage>;
    identity: { device: string; imageId?: string | null };
    /** After the package is verified and active (or already was). */
    done?(changed: boolean): void;
  };
  /** False: the defaults are skipped (a pinned session). True: the caller has ticked modules to install (the install itself skips an empty list). */
  defaults: boolean;
  /**
   * 'always' (the default, a flash: the runtime is new): refresh the services. 'if-needed' (a boot of a runtime the app already knows): only when the
   * package changed or modules are to be installed; with neither, nothing on the runtime changed and there is nothing to refresh.
   */
  services?: 'always' | 'if-needed';
  install?: Pick<InstallOptions, 'signal' | 'stillBooting' | 'page'>;
}

export interface ProvisionResult {
  /** Whether the package step wrote or restarted anything; undefined when the step did not run. */
  packageChanged?: boolean;
  /** What the card file step did (`cardUpdateLines`); empty when it did not run. */
  cardLines: string[];
  defaults: InstallOutcome;
}

export async function provision(
  target: ProvisionTarget,
  installer: Pick<ModuleInstaller, 'run'>,
  plan: ProvisionPlan,
): Promise<ProvisionResult> {
  const { check, progress, log } = target;
  // the one reading of "the emulated CPU still advances": the package wait and the module install restart share it
  const stillBooting = target.controllerStatus && bootProgress(target.controllerStatus);
  let packageChanged: boolean | undefined;
  let cardLines: string[] | undefined;
  const refresh = async (): Promise<void> => {
    progress(undefined, 'Refreshing services');
    try {
      const replaced = await target.refreshServices(target.signal);
      if (replaced.length) log({ level: 'info', text: `services replaced: ${replaced.join(', ')}` });
    } catch (e) {
      // a cancel stops the run; any other failure is logged and the defaults still run
      target.signal?.throwIfAborted();
      log({
        level: 'error',
        text: `Services: ${errorText(e)}. The boot or flash is done; Install on the Transfer page replaces them.`,
      });
    }
  };
  if (plan.systemPackage) {
    const sp = plan.systemPackage;
    const step = target.packageStep ?? (<T>(run: (p: ProvisionTarget['progress']) => Promise<T>) => run(progress));
    packageChanged = await step(async (report) => {
      const pkg = await sp.read();
      target.signal?.throwIfAborted();
      check();
      report(undefined, 'Checking system package');
      // the card files first: a run that stops here leaves the package out of date, so the next run does the rest
      const beforeWrite = async () => {
        try {
          cardLines = await target.updateCardFiles(pkg, report);
        } catch (e) {
          target.signal?.throwIfAborted();
          throw new CardFilesError(e);
        }
        for (const line of cardLines) log({ level: 'info', text: line });
        check();
      };
      return activateSystemPackage(await target.session(), pkg, {
        identity: sp.identity,
        check,
        signal: target.signal,
        beforeWrite,
        beforeRestart: target.beforeRestart,
        stillBooting,
        progress: report,
      });
    });
    sp.done?.(packageChanged);
  }
  check();
  if (!cardLines && (plan.services !== 'if-needed' || packageChanged || plan.defaults)) await refresh();
  check();
  const ran = { packageChanged, cardLines: cardLines ?? [] };
  if (!plan.defaults) return { ...ran, defaults: { kind: 'skipped' } };
  const defaults = await installer.run(plan.device, {
    where: plan.where,
    stillBooting,
    ...plan.install,
    progress: ({ done, total, text }) => progress(done / total, text),
  });
  return { ...ran, defaults };
}
