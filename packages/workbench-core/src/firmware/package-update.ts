// The update without a flash: one step that can be run again after any stop, by any Workbench. The same step for the Transfer page (desktop app
// and site) and for `wb transfer update`. This file owns its order: the install rule (the planner of the package), the new package staged beside
// the live one, the record and the old files (update-record.ts), the card files (card-update.ts), the swap, one restart. The boot selection is not
// written.
import { fileHashHex, type DkInfoFull, type DkSession } from '@digi/dk-session';
import {
  activateSystemPackage,
  CardFilesError,
  FlashNeededError,
  type SystemPackage,
  type SystemPackageAction,
} from '../runtime/activate-system-package.ts';
import { notLoadedText, readBootSelection, selectionLostText } from '../transfer/boot-selection.ts';
import { cardUpdateLines, type CardUpdateResult } from './card-update.ts';
import { readRunning } from './running-package.ts';
import { createUpdateRecord } from './update-record.ts';
import { updateState } from './update-state.ts';

/** The new package is on the card and the device did not start it: the way back is offered. The caller says how to take it. */
export class PackageNotStartedError extends Error {
  override name = 'PackageNotStartedError';
  constructor(cause?: unknown) {
    super('The new system package did not start.', { cause });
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
  /** `updateCardFiles` for this package; `replacing` gets the paths of the files that will be replaced, before the first write. */
  updateCardFiles(replacing: (paths: string[]) => Promise<void>): Promise<CardUpdateResult>;
}

export interface PackageUpdateResult {
  /** Whether anything was written or restarted. */
  changed: boolean;
  /** For a person. */
  lines: string[];
  /** Why a flash is needed; nothing was changed. */
  flashNeeded?: string;
}

/** On the card and verified, but not running: a run that stopped before the restart, here or with another Workbench. */
const RESTART_AGAIN: readonly SystemPackageAction[] = ['restart', 'wait_for_boot', 'confirm_support'];

export async function updatePackage(input: PackageUpdateInput): Promise<PackageUpdateResult> {
  const { session, pkg, signal, check } = input;
  const record = createUpdateRecord(session);
  const to = fileHashHex(pkg.bytes);
  const first = await readRunning(session);
  const { info, running } = first;
  const runs = running.support;
  const state = updateState(await record.read(), await record.card(), running);
  if (state === 'complete' || state === 'stale') await record.clear();
  const selected = await readBootSelection(session);
  let card: CardUpdateResult | undefined;
  let changed: boolean;
  try {
    changed = await activateSystemPackage(
      session,
      {
        ...pkg,
        plan: async (facts) => {
          const actions = await pkg.plan(facts);
          return actions.length === 0 && running.hash !== to ? RESTART_AGAIN : actions;
        },
      },
      {
        ...input,
        // without module support the same step is the recovery of the package
        repair: !runs,
        cardFiles: async () => {
          await record.unkeep();
          // the record first: from here on, any Workbench sees that an update is not complete
          await record.keep(to, [], runs);
          card = await input.updateCardFiles((paths) => record.keep(to, paths, runs));
          check();
        },
        staged: {
          put: async (onProgress) => {
            await record.requireRoom(info, pkg.bytes);
            await record.stage(pkg.bytes, onProgress);
          },
          verify: () => record.verifyStaged(pkg.bytes),
          commit: () => record.swap(),
        },
      },
    );
    if (changed && (await readRunning(session)).running.hash !== to) throw new PackageNotStartedError();
  } catch (e) {
    signal?.throwIfAborted();
    if (e instanceof FlashNeededError) return refused(e, info);
    if (e instanceof CardFilesError) throw e;
    const down = await readRunning(session)
      .then(async (now) => !now.running.support && !!(await record.read()))
      .catch(() => false);
    throw down ? new PackageNotStartedError(e) : e;
  }
  // nothing was written and an update is not complete: this Workbench brings the old package, and the old files stay for the way back
  if (changed || state !== 'pending') await record.clear();
  if (!changed) return { changed, lines: ['The system package is already active.'] };
  const failed = notLoadedText(await session.loadStates());
  const lost = selectionLostText(selected, await readBootSelection(session));
  const lines = [...(card ? cardUpdateLines(card) : []), ...[failed, lost].filter((l) => l !== undefined)];
  return { changed, lines: [...lines, 'System package verified and active.'] };
}

/** The refusal, with the id of the device's image: the word that names a proven image in syspkg/cores.toml. */
const refused = (e: FlashNeededError, info: DkInfoFull): PackageUpdateResult => ({
  changed: false,
  lines: [e.message, `Image id of this device: ${info.image_id ?? 'none'}.`],
  flashNeeded: e.message,
});
