// The Provisioner: the one post-boot step after a runtime is up, whichever route got it there (a flash of the device or of the emulator, or
// the workbench's direct boot). The order: the card files go to the wanted state (card/update.ts), then the package is written, then the default
// modules are installed (ModuleInstaller). Where the package needs no restart, the card files go to the state that fits the package on the card.
// The callers keep their routes and their wording; this owns the order and the skips. A system package or target failure, or a card file failure
// before the package, throws (nothing after it runs, and the package stays as it was); a later card file or module failure is logged and
// reflected in the result, never thrown.
import { bootProgress, type EmuStatus } from '@digi/dk-session';
import { activateSystemPackage, type SystemPackage } from '../runtime/activate-system-package.ts';
import type { FirmwareRun } from './env.ts';
import type { InstallOutcome, InstallOptions, ModuleInstaller } from './module-installer.ts';
import { cardUpdateLines, type CardUpdateResult } from '../card/update.ts';
import { createRestartDue, restartLines, type RestartDue } from '../card/restart.ts';
import { errorText } from '@digi/error-text';

/** What the Provisioner needs of the runtime that is up: its session, the card's files, the log and the progress line. */
export interface ProvisionTarget {
  /** Throws when the target is not the one the run began on. */
  check(): void;
  signal?: AbortSignal;
  progress(fraction: number | undefined, text: string): void;
  /** The session the system package is written over. */
  session(): Promise<Parameters<typeof activateSystemPackage>[0]>;
  /**
   * The card files to the wanted state (`updateCardFiles`): to the version of `pkg`, before it is written (when a restart is due), else to the
   * package on the card.
   */
  updateCardFiles(
    pkg: SystemPackage | undefined,
    progress: ProvisionTarget['progress'],
    restart: RestartDue,
  ): Promise<CardUpdateResult>;
  /** Capture independent restart evidence before the guest RESTART of the package. */
  beforeRestart?: () => Promise<() => Promise<void>>;
  /** The emulator controller's `status`: the package restart waits on while it shows a boot moving (`bootProgress`) instead of timing out. */
  controllerStatus?: () => Promise<EmuStatus>;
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
   * The card files where no package restart is due. 'always' (the default, a flash: the runtime is new): bring them to the wanted state.
   * 'if-needed' (a boot of a runtime the app already knows): only when the package changed or modules are to be installed; with neither, nothing on
   * the runtime changed, and the card is not read.
   */
  cardFiles?: 'always' | 'if-needed';
  install?: Pick<InstallOptions, 'signal' | 'stillBooting' | 'page'>;
}

export interface ProvisionResult {
  /** Whether the package step wrote or restarted anything; undefined when the step did not run. */
  packageChanged?: boolean;
  /** What the card file step did (`cardUpdateLines`); empty when it did not run or had nothing to say. */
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
  /** What the card file step did, once it ran. */
  let card: CardUpdateResult | undefined;
  const bring = async (
    pkg: SystemPackage | undefined,
    report: ProvisionTarget['progress'],
    restart: RestartDue = createRestartDue(),
  ): Promise<void> => {
    card = await target.updateCardFiles(pkg, report, restart);
    for (const line of cardUpdateLines(card)) log({ level: 'info', text: line });
  };
  if (plan.systemPackage) {
    const sp = plan.systemPackage;
    const step = target.packageStep ?? (<T>(run: (p: ProvisionTarget['progress']) => Promise<T>) => run(progress));
    packageChanged = await step(async (report) => {
      const pkg = await sp.read();
      target.signal?.throwIfAborted();
      check();
      report(undefined, 'Checking system package');
      const cardFiles = async () => {
        await bring(pkg, report);
        check();
      };
      return activateSystemPackage(await target.session(), pkg, {
        identity: sp.identity,
        check,
        signal: target.signal,
        cardFiles,
        beforeRestart: target.beforeRestart,
        stillBooting,
        progress: report,
      });
    });
    sp.done?.(packageChanged);
  }
  check();
  /** No package restart follows the card step, and the device runs something else than the card holds (also when the step threw). */
  let replaced = false;
  if (!card && (plan.cardFiles !== 'if-needed' || packageChanged || plan.defaults)) {
    progress(undefined, 'Checking card files');
    const restart = createRestartDue();
    try {
      await bring(undefined, progress, restart);
    } catch (e) {
      // a cancel stops the run; any other failure is logged and the defaults still run
      target.signal?.throwIfAborted();
      log({
        level: 'error',
        text: `Card files: ${errorText(e)}. The boot or flash is done; Install on the Transfer page replaces them.`,
      });
    }
    // the step's value, or after a throw what it had said by then
    replaced = restart.due() || !!(card as CardUpdateResult | undefined)?.restartDue;
  }
  check();
  const defaults: InstallOutcome = plan.defaults
    ? await installer.run(plan.device, {
        where: plan.where,
        stillBooting,
        replaced,
        ...plan.install,
        progress: ({ done, total, text }) => progress(done / total, text),
      })
    : { kind: 'skipped' };
  const cardLines = card ? cardUpdateLines(card) : [];
  // no install restarted the runtime: the person is told
  cardLines.push(...restartLines(replaced && defaults.kind !== 'done'));
  return { packageChanged, cardLines, defaults };
}
