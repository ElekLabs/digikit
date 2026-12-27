// The Provisioner: the one post-boot step after a runtime is up, whichever route got it there (a flash of the device or of the emulator, or
// the workbench's direct boot): activate the system package, refresh the services on the card, then install the default modules (ModuleInstaller).
// Where the card may be changed without a click and the package needs a restart, the stale modules and the services go on the card before that restart.
// The callers keep their routes and their wording; this owns the order and the skips. A system package or target failure throws (nothing after it
// runs); a service or module failure is logged and reflected in the result, never thrown: the boot or flash before it stays done.
import { bootProgress, type EmuStatus } from '@digi/dk-session';
import { activateSystemPackage, type SystemPackage } from '../runtime/activate-system-package.ts';
import type { FirmwareRun } from './env.ts';
import type { InstallOutcome, InstallOptions, ModuleInstaller } from './module-installer.ts';
import { errorText } from '@digi/error-text';

/** What the Provisioner needs of the runtime that is up: its session, the card's service refresh, the log and the progress line. */
export interface ProvisionTarget {
  /** Throws when the target is not the one the run began on. */
  check(): void;
  signal?: AbortSignal;
  progress(fraction: number | undefined, text: string): void;
  /** The session the system package is written over. */
  session(): Promise<Parameters<typeof activateSystemPackage>[0]>;
  /**
   * Given only where the card may be changed without a click (the emulator's own boot): put builds of the card's modules that a runtime of version
   * `runtime` would refuse as stale on the card. It runs, with the services refresh, only when a package restart is due, before that restart.
   */
  updateCardModules?: (runtime: number, progress: ProvisionTarget['progress']) => Promise<void>;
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
  /** `services`: they were refreshed before the package restart, so that boot loaded them and nothing is left to do after it. */
  const before = { services: false, tried: false };
  /** `restartDue`: the restart that loads what this writes is still to come. */
  const refresh = async (restartDue = false): Promise<boolean> => {
    progress(undefined, 'Refreshing services');
    try {
      const replaced = await target.refreshServices(target.signal);
      // the try before the restart failed: that boot loaded the old files
      const late = before.tried ? '. Reload the emulator to load them' : '';
      if (replaced.length) log({ level: 'info', text: `services replaced: ${replaced.join(', ')}${late}` });
      return true;
    } catch (e) {
      // a cancel stops the run; any other failure is logged and the defaults still run
      target.signal?.throwIfAborted();
      log({
        level: 'error',
        text: restartDue
          ? `Services: ${errorText(e)}. They are tried again after the restart.`
          : `Services: ${errorText(e)}. The boot or flash is done; Install on the Transfer page replaces them.`,
      });
      return false;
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
      const update = target.updateCardModules;
      // modules, then services, then the package: the services' clean-up sees the new modules, and the package stays out of date until both are done
      const beforeWrite =
        update &&
        (async () => {
          try {
            await update(pkg.runtime, report);
          } catch (e) {
            target.signal?.throwIfAborted();
            log({
              level: 'error',
              text: `Card modules: ${errorText(e)}. Update Card Modules tries again after the boot.`,
            });
          }
          check();
          before.services = await refresh(true);
          before.tried = true;
          check();
        });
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
  if (!before.services && (plan.services !== 'if-needed' || packageChanged || plan.defaults)) await refresh();
  check();
  if (!plan.defaults) return { packageChanged, defaults: { kind: 'skipped' } };
  const defaults = await installer.run(plan.device, {
    where: plan.where,
    stillBooting,
    ...plan.install,
    progress: ({ done, total, text }) => progress(done / total, text),
  });
  return { packageChanged, defaults };
}
