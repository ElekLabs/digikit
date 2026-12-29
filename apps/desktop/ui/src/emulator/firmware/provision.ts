// What the Provisioner does after a boot of this workbench: the system package for a patched image, the services on the card, the ticked defaults
// (a pinned workspace skips the defaults, an image with a flash hash skips the package).
// It runs inside the boot's own job; the package is a job of its own in the target group. An abort of the run ends it `cancelled`.
import { provision, type ProvisionTarget } from '@digi/workbench-core/firmware/provisioner.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import { JobBusyError, type JobHandle, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import type { activateSystemPackage, SystemPackage } from '@digi/workbench-core/runtime/activate-system-package.ts';
import type { LogWriter } from '../../log/log';
import { failureEntry } from '../../log/log-core';
import type { SetupResult } from '../run-state';
import type { StatusMessage } from '../../shell/status-message';
import { errorText } from '@digi/error-text';

/** What a boot asks the Provisioner for. */
export interface Setup {
  device: string;
  imageId: unknown;
  /** The runtime the boot was made on: another one by the time the setup runs is a firmware that changed. */
  runtime: unknown;
  generation: number;
  package: boolean;
  defaults: boolean;
}

/** How the setup ended: as a `SetupResult` (`installed`: the defaults went on the card, which the caller reports to the card's owner; `failed`: what could not be installed and why), or stopped by an abort of the run. */
export type Provisioned = SetupResult | 'cancelled';

export interface ProvisioningDeps {
  /** The app's lifetime. */
  signal: AbortSignal;
  runtime(): unknown;
  generation(): number;
  jobs: Pick<JobsApp, 'runJob'>;
  installer: Pick<ModuleInstaller, 'run'>;
  refreshServices: (device: string, signal?: AbortSignal) => Promise<string[]>;
  /** The card's modules that the runtime of the package will refuse (`replaceStaleModules`); absent where the app has none. */
  cardModules?: {
    compilerReady(): boolean;
    replaceStale(
      device: string,
      runtime: number,
      signal: AbortSignal,
      line: (text: string) => void,
    ): Promise<{ replaced: string[]; compileSeconds?: number; unread?: string }>;
  };
  systemPackage?: { read(): Promise<SystemPackage>; session(): Promise<Parameters<typeof activateSystemPackage>[0]> };
  controllerStatus(): Promise<object>;
  cancelControllerJob(): void;
  logWriter: Pick<LogWriter, 'logInput'>;
  message: Pick<StatusMessage, 'confirm'>;
  bumpCardRefresh(): void;
}

export function createProvisioning(deps: ProvisioningDeps) {
  const { logInput } = deps.logWriter;

  /**
   * Before the restart for the system package: one restart then loads the package, the services and the rebuilt modules. A compiler that is still
   * building is not waited for: the modules stay as they are, for the notice after the boot.
   */
  async function updateModules(
    cardModules: NonNullable<ProvisioningDeps['cardModules']>,
    device: string,
    runtime: number,
    signal: AbortSignal,
    log: ProvisionTarget['log'],
    line: (text: string) => void,
  ) {
    if (!cardModules.compilerReady()) {
      log({
        level: 'info',
        text: 'The module compiler is not built yet: any outdated card modules are left for Update Card Modules.',
      });
      return;
    }
    const { replaced, compileSeconds, unread } = await cardModules.replaceStale(device, runtime, signal, line);
    if (unread)
      log({
        level: 'info',
        text: `The card's boot selection could not be read, so no card module was updated before the restart: ${unread}`,
      });
    if (compileSeconds !== undefined)
      log({ level: 'info', text: `The restart waited ${compileSeconds.toFixed(1)} s for card modules to compile.` });
    if (replaced.length)
      log({ level: 'info', text: `card modules updated before the restart: ${replaced.join(', ')}` });
  }

  async function setup(wanted: Setup, run: AbortSignal, job: JobHandle): Promise<Provisioned> {
    let failed: { what: string; reason: string; fix?: string } | undefined;
    const ended = () => deps.signal.aborted || run.aborted;
    let packageDone = !wanted.package;
    let installed = false;
    const stop = new AbortController();
    const stopSignal = AbortSignal.any([deps.signal, run, stop.signal]);
    const cancel = () => {
      stop.abort();
      deps.cancelControllerJob();
    };
    const check = () => {
      if (wanted.generation !== deps.generation() || wanted.runtime !== deps.runtime())
        throw new Error('The emulator firmware changed.');
    };
    const log: ProvisionTarget['log'] = (entry) => logInput({ source: 'firmware', ...entry });
    try {
      job.progress(undefined, 'Setting up the runtime');
      const result = await provision(
        {
          check,
          signal: stopSignal,
          progress: job.progress,
          controllerStatus: async () => (await deps.controllerStatus()) ?? {},
          session: () => deps.systemPackage!.session(),
          refreshServices: () => deps.refreshServices(wanted.device, stopSignal),
          updateCardModules:
            deps.cardModules &&
            ((runtime, progress) =>
              updateModules(deps.cardModules!, wanted.device, runtime, stopSignal, log, (text) =>
                progress(undefined, text),
              )),
          log,
          packageStep: (work) =>
            deps.jobs.runJob('Installing system package', { group: 'target', cancel }, (j) => work(j.progress)),
        },
        deps.installer,
        {
          device: wanted.device,
          where: 'emulator',
          systemPackage: wanted.package
            ? {
                async read() {
                  const pkg = await deps.systemPackage!.read();
                  // the package is written only to the image the controller reported: without its id the target cannot be told from another firmware
                  if (typeof wanted.imageId !== 'string') throw new Error('The booted firmware reported no image id.');
                  return pkg;
                },
                identity: { device: wanted.device, imageId: wanted.imageId as string },
                done: (changed) => {
                  packageDone = true;
                  log({
                    level: 'info',
                    text: changed ? 'System package verified and active.' : 'System package already active.',
                  });
                },
              }
            : undefined,
          defaults: wanted.defaults,
          services: 'if-needed',
          install: { signal: stopSignal, page: false },
        },
      );
      if (ended()) return 'cancelled';
      const { defaults } = result;
      if (defaults.kind === 'done') {
        deps.message.confirm(`Default modules ready. ${defaults.ids.join(', ')}`);
        installed = true;
      } else if (defaults.kind === 'failed') {
        const what = defaults.moduleId ? `default module ${defaults.moduleId}` : 'default modules';
        failed = { what, reason: defaults.message };
      }
    } catch (e) {
      if (ended()) return 'cancelled';
      if (e instanceof JobBusyError && !wanted.package) return 'done';
      const problem = stopSignal.aborted
        ? 'Setup was stopped. The package may already be on the card.'
        : e instanceof JobBusyError
          ? 'The target is busy.'
          : errorText(e);
      if (!packageDone) {
        const detail = `${problem} If the target is still core-only, choose Transfer → Modules → Install system package. Otherwise reload the firmware again.`;
        logInput(failureEntry('firmware', 'system package setup', detail));
        failed = { what: 'the system package', reason: problem, fix: 'Build it with nx run core/runtime:package.' };
      } else {
        logInput(failureEntry('firmware', 'default modules', problem));
        failed = { what: 'the default modules', reason: problem };
      }
    } finally {
      // The private card is already mounted. Keep it tracked so the user can save, close, or install the package manually.
      if (!deps.signal.aborted) deps.bumpCardRefresh();
    }
    return failed ? { kind: 'failed', ...failed } : installed ? 'installed' : 'done';
  }

  return { setup };
}
