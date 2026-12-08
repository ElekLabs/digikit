// What the Provisioner does after a boot of this workbench: the system package for a patched image, the services on the card, the ticked defaults
// (a pinned workspace skips the defaults, an image with a flash hash skips the package), and the one Log line of a module the runtime refused.
// It runs inside the boot's own job; the package is a job of its own in the target group. An abort of the run ends it `cancelled`.
import { provision, type ProvisionTarget } from '@digi/workbench-core/firmware/provisioner.ts';
import type { ModuleInstaller } from '@digi/workbench-core/firmware/module-installer.ts';
import { JobBusyError, type JobHandle, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import type { ModuleState } from '@digi/dk-session';
import type { activateSystemPackage, SystemPackage } from '@digi/workbench-core/runtime/activate-system-package.ts';
import type { LogWriter } from '../../log';
import { contractLine, failureEntry } from '../../log-core';

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** What a boot asks the Provisioner for. */
export interface Setup {
  device: string;
  imageId: unknown;
  /** The runtime the boot was made on: another one by the time the setup runs is a firmware that changed. */
  runtime: unknown;
  generation: number;
  package: boolean;
  defaults: boolean;
  /** After the defaults were installed: the card is set up (the workspace records it). */
  setUpDone?: () => void;
}

/** How the setup ended: done, stopped by an abort of the run, or a package that could not be written (the callers keep their last-firmware choice). */
export type Provisioned = 'done' | 'cancelled' | 'failed';

export interface ProvisioningDeps {
  /** The app's lifetime. */
  signal: AbortSignal;
  runtime(): unknown;
  generation(): number;
  jobs: Pick<JobsApp, 'runJob'>;
  installer: Pick<ModuleInstaller, 'run'>;
  refreshServices: (device: string, signal?: AbortSignal) => Promise<string[]>;
  systemPackage?: { read(): Promise<SystemPackage>; session(): Promise<Parameters<typeof activateSystemPackage>[0]> };
  controllerStatus(): Promise<object>;
  cancelControllerJob(): void;
  /** Resolves with the modules of the boot and their load codes once the runtime reports its module load done (a firmware event). */
  modulesLoaded?: () => Promise<ModuleState[]>;
  logWriter: Pick<LogWriter, 'logInput'>;
  setReloadNote(note: string): void;
  bumpCardRefresh(): void;
}

export function createProvisioning(deps: ProvisioningDeps) {
  const { logInput } = deps.logWriter;

  async function setup(wanted: Setup, run: AbortSignal, job: JobHandle): Promise<Provisioned> {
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
        deps.setReloadNote(`Default modules ready. ${defaults.ids.join(', ')}`);
        installed = true;
      } else if (defaults.kind === 'failed')
        deps.setReloadNote(`${defaults.moduleId ? `default module ${defaults.moduleId}` : 'default modules'} failed`);
      if (installed) wanted.setUpDone?.();
    } catch (e) {
      if (ended()) return 'cancelled';
      if (e instanceof JobBusyError && !wanted.package) return 'done';
      const problem = stopSignal.aborted
        ? 'Setup was stopped. The package may already be on the card.'
        : e instanceof JobBusyError
          ? 'The target is busy.'
          : message(e);
      if (!packageDone) {
        const detail = `${problem} If the target is still core-only, choose Transfer → Modules → Install system package. Otherwise reload the firmware again.`;
        deps.setReloadNote(`System package install failed. ${detail}`);
        logInput(failureEntry('firmware', 'system package setup', detail));
      } else {
        deps.setReloadNote(`Default modules failed. ${problem}`);
        logInput(failureEntry('firmware', 'default modules', problem));
      }
    } finally {
      // The private card is already mounted. Keep it tracked so the user can save, close, or install the package manually.
      if (!deps.signal.aborted) deps.bumpCardRefresh();
    }
    return packageDone ? 'done' : 'failed';
  }

  /** One Log line for a module the runtime refused for its runtime, read when the runtime reports its modules loaded (not at a set time). */
  async function contractCheck(generation: number) {
    try {
      const states = await deps.modulesLoaded!();
      if (deps.signal.aborted || generation !== deps.generation()) return;
      const line = contractLine(states);
      if (line) logInput({ source: 'firmware', level: 'info', text: line });
    } catch {
      /* the boot ended, or the runtime has no debug module to report on: no line */
    }
  }

  return { setup, contractCheck };
}
