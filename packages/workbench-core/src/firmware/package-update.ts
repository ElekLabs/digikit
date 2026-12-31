// The update without a flash: one step that can be run again after any stop. The same step for the Transfer page (desktop app and site) and for
// `wb transfer update`. This file owns its order: the install rule (the planner of the package), the copy of the old package and of the files to be
// replaced (package-backup.ts), the card files (card-update.ts), the package, verified, one restart. The boot selection is not written.
import type { DkInfoFull, DkSession } from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import {
  activateSystemPackage,
  type SystemPackage,
  type SystemPackageAction,
} from '../runtime/activate-system-package.ts';
import { moduleSupport } from '../runtime/system-package.ts';
import { notLoadedText, readBootSelection, selectionLostText } from '../transfer/boot-selection.ts';
import { cardUpdateLines, type CardUpdateResult } from './card-update.ts';
import type { PackageBackup } from './package-backup.ts';
import { CardFilesError } from './provisioner.ts';

/** The start of the planner's answer when the flashed part cannot run the package (patchkit `install_plan.rs`, `FLASH_NEEDED`). */
const FLASH_NEEDED = 'Flash needed';

/** The update needs a flash. The message is the reason; nothing was changed. */
export class FlashNeededError extends Error {
  override name = 'FlashNeededError';
}

/** The new package is on the card and the device did not start it: the way back is offered. */
export class PackageNotStartedError extends Error {
  override name = 'PackageNotStartedError';
  constructor(cause: unknown) {
    super('The new system package did not start. Press Put Old Package Back.', { cause });
  }
}

/** What a caller gives to every restart for a system package (`activateSystemPackage`). */
export type Activation = Pick<
  Parameters<typeof activateSystemPackage>[2],
  'check' | 'signal' | 'identity' | 'progress' | 'stillBooting' | 'beforeRestart'
>;

export interface PackageUpdateInput extends Activation {
  session: DkSession;
  pkg: SystemPackage;
  backup: PackageBackup;
  /** The device has no module support: the recovery of the package (`activateSystemPackage`). */
  repair?: boolean;
  /** `updateCardFiles` for this package; `replacing` gets the paths of the files that will be replaced, before the first write. */
  updateCardFiles(replacing: (paths: string[]) => Promise<void>): Promise<CardUpdateResult>;
}

export interface PackageUpdateResult {
  /** Whether anything was written or restarted. */
  changed: boolean;
  /** For a person: the card files, the modules that did not load and the entries that are no longer selected. */
  lines: string[];
}

const RESTART_AGAIN: readonly SystemPackageAction[] = ['restart', 'wait_for_boot', 'confirm_support'];

const readInfo = (session: DkSession): Promise<DkInfoFull> => session.probe((q) => session.info(q), true);

export async function updatePackage(input: PackageUpdateInput): Promise<PackageUpdateResult> {
  const { session, pkg, backup, signal, check } = input;
  const info = await readInfo(session);
  const runs = await moduleSupport(info, () => session.modules());
  // a copy is there: an earlier run wrote towards a package that has not been seen to start
  const pending = !!(await backup.read(info));
  const selected = await readBootSelection(session);
  let card: CardUpdateResult | undefined;
  let changed: boolean;
  try {
    changed = await activateSystemPackage(
      session,
      {
        ...pkg,
        plan: async (facts) => {
          let actions;
          try {
            actions = await pkg.plan(facts);
          } catch (e) {
            const why = errorText(e);
            throw why.includes(FLASH_NEEDED) ? new FlashNeededError(why, { cause: e }) : e;
          }
          // on the card and verified, but maybe not started: a run that stopped before the restart
          return actions.length === 0 && pending ? RESTART_AGAIN : actions;
        },
      },
      {
        ...input,
        beforeWrite: async () => {
          try {
            // the copy is of a package that runs: without module support there is nothing to keep
            card = await input.updateCardFiles(async (paths) => {
              if (runs) await backup.keepFromCard(session, info, pkg.bytes, paths);
            });
          } catch (e) {
            signal?.throwIfAborted();
            throw new CardFilesError(e);
          }
          check();
        },
      },
    );
  } catch (e) {
    signal?.throwIfAborted();
    if (e instanceof FlashNeededError || e instanceof CardFilesError) throw e;
    const down = await readInfo(session)
      .then(async (now) => !(await moduleSupport(now, () => session.modules())) && !!(await backup.read(now)))
      .catch(() => false);
    throw down ? new PackageNotStartedError(e) : e;
  }
  await backup.release(info);
  if (!changed) return { changed, lines: [] };
  const failed = notLoadedText(await session.loadStates());
  const lost = selectionLostText(selected, await readBootSelection(session));
  const lines = [...(card ? cardUpdateLines(card) : []), ...[failed, lost].filter((l) => l !== undefined)];
  return { changed, lines };
}
