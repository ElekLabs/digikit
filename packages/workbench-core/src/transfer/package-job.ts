// The system package jobs of the Transfer page on the selected target: what is offered, the install, the way back and the removal of old files. It binds the target, runs an
// emulator job as one, and gives the steps (firmware/package-update.ts, package-restore.ts, package-remove.ts) what the app has. The page shows and asks.
import type { PackageOffer } from '../firmware/package-offer.ts';
import { removeOldFiles } from '../firmware/package-remove.ts';
import { restorePackage } from '../firmware/package-restore.ts';
import { PackageNotStartedError, updatePackage } from '../firmware/package-update.ts';
import { allRead } from '../firmware/way-back-warnings.ts';
import type { TransferApp } from './app.ts';
import { eventText, type TransferEvent } from './transfer-core.ts';

export interface PackageJobResult {
  /** For the log. */
  lines: string[];
  /** Why a flash is needed; nothing was changed. */
  flashNeeded?: string;
  /** What the user has to read before the way back; nothing was changed. */
  warnings?: string[];
}

interface OnTarget {
  binding: ReturnType<TransferApp['target']['bindSession']>;
  where: 'device' | 'emulator';
  signal: AbortSignal;
}

/** Undefined where the app has no system package to give. */
export function createPackageJobs(app: TransferApp) {
  const update = app.env.extras?.systemUpdate;
  if (!update) return undefined;
  const progress = (fraction: number | undefined, text: string) => app.state.jobProgress(fraction, text);

  /** A job that restarts the selected target; on the emulator it is an emulator job. */
  async function onTarget(what: string, work: (on: OnTarget) => Promise<PackageJobResult>): Promise<PackageJobResult> {
    const binding = app.target.bindSession();
    const where = binding.target.kind === 'emulator' ? 'emulator' : 'device';
    let result: PackageJobResult = { lines: [] };
    const go = async () => {
      const controller = new AbortController();
      const unbind = binding.beforeLeave(async () => controller.abort());
      try {
        result = await work({ binding, where, signal: controller.signal });
      } finally {
        unbind();
      }
    };
    if (where === 'emulator') await app.jobs.runJob(what, { group: 'emulator' }, go);
    else await go();
    return result;
  }

  return {
    async offer(): Promise<PackageOffer> {
      return app.backend.packageOffer(await update.package());
    },
    /** `again`: the page has said that this package did not start last time. */
    install: (again = false) =>
      onTarget('Installing system package', async ({ binding, where, signal }) => {
        const pkg = await update.package();
        const note = (text: string) => progress(undefined, text);
        const onEvent = (e: TransferEvent) => note(eventText(e));
        const cardStep = (brought?: typeof pkg, replacing?: (paths: string[]) => Promise<void>) =>
          app.backend.updateCardFiles(brought, onEvent, where, note, signal, { replacing });
        try {
          return await updatePackage({
            session: await binding.session(),
            pkg,
            again,
            updateCardFiles: (replacing) => cardStep(pkg, replacing),
            settleCardFiles: () => cardStep(),
            check: binding.check,
            signal,
            progress,
          });
        } catch (e) {
          if (!(e instanceof PackageNotStartedError)) throw e;
          const button = e.back ? 'Put Old System Package Back' : 'Install System Package';
          throw new Error(`${e.message} Then press ${button}.`, { cause: e });
        }
      }),
    /** `read`: the warnings that the page has shown. Another warning stops the way back again. */
    putBack: (read: readonly string[] = []) =>
      onTarget('Putting the old system package back', async ({ binding, signal }) =>
        restorePackage({
          session: await binding.session(),
          check: binding.check,
          signal,
          progress,
          proceed: async (warnings) => allRead(warnings, read),
        }),
      ),
    removeOld: () =>
      onTarget('Removing the old files', async ({ binding }) => removeOldFiles({ session: await binding.session() })),
  };
}
