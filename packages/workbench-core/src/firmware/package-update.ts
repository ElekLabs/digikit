// The update without a flash: one step that can be run again after any stop, by any Workbench. The step of the Transfer page (desktop app and
// site). This file owns its order: kept files back in their places, the install rule (the planner of the package), the record, the new package
// staged beside the live one, the card files (card/update.ts), the swap, one restart. When the new package and the selected
// modules work, the update is complete and the old files stay (update-state.ts). The boot selection is not written.
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { fileHashHex, poll, PollTimeout, type DkInfoFull, type DkSession, type ModuleState } from '@digi/dk-session';
import {
  activateSystemPackage,
  CardFilesError,
  FlashNeededError,
  type SystemPackage,
  type SystemPackageAction,
} from '../runtime/activate-system-package.ts';
import { notLoadedText, readBootSelection, selectionLostText } from '../transfer/boot-selection.ts';
import { cardUpdateLines, type CardUpdateResult } from '../card/update.ts';
import { restartLines } from '../card/restart.ts';
import { NoRoomForMovesError } from '../card/kept-update.ts';
import { errorText } from '@digi/error-text';
import { readRunning } from './running-package.ts';
import { createUpdateRecord, savedLines, type UpdateRecord } from './update-record.ts';
import { didNotStart, hasWayBack, isComplete, isKept, upToDate, type Running } from './update-state.ts';

const KEPT = 'The old system package and the old files stay on the card until the next update.';

/** The words for a package that did not start: after enough bad boots the core leaves a hanging package out, and the screen says CORE ONLY. */
const NOT_STARTED = `The new system package did not start. If the device does not answer, turn it off and on until it shows CORE ONLY (at most ${BOOT_LEVEL.CORE_ONLY_AFTER} times).`;

/** The new package is on the card and the device did not start it. `back`: the old one is on the card too. The caller says what to do. */
export class PackageNotStartedError extends Error {
  override name = 'PackageNotStartedError';
  readonly back: boolean;
  constructor(back: boolean, cause?: unknown) {
    super(NOT_STARTED, { cause });
    this.back = back;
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
  /** `updateCardFiles` for the package that is brought. `replacing` gets the paths of the files that will be replaced, before the first write. */
  updateCardFiles(replacing: (paths: string[]) => Promise<void>): Promise<CardUpdateResult>;
  /** `updateCardFiles` with nothing brought: the card step for the package on the card, after this one when no update is open. */
  settleCardFiles?(): Promise<CardUpdateResult>;
  /** Start the package although it did not start last time; the caller has said so to the user. */
  again?: boolean;
}

export interface PackageUpdateResult {
  /** Whether anything was written or restarted. */
  changed: boolean;
  /** For a person. */
  lines: string[];
  /** Why a flash is needed; nothing was changed. */
  flashNeeded?: string;
  /** This package did not start last time; nothing was changed. */
  didNotStart?: true;
}

/** On the card and verified, but not running: a run that stopped before the restart, here or with another Workbench. */
const RESTART_AGAIN: readonly SystemPackageAction[] = ['restart', 'wait_for_boot', 'confirm_support'];

/** How long a boot may take to load the selected modules. */
const LOAD_MS = 90_000;
/** The LOADS result of a module that is still loading. */
const LOADING = 1;

/** The boot selection when no module of it is loading any more; undefined when one still is after `LOAD_MS`. */
export async function settledLoads(session: DkSession): Promise<ModuleState[] | undefined> {
  try {
    return await poll(
      session.clock,
      () => session.loadStates(),
      (states) => states.every((m) => m.result !== LOADING),
      { withinMs: LOAD_MS, intervalMs: session.clock.pollMs ?? 400, message: 'The modules did not finish loading.' },
    );
  } catch (e) {
    if (e instanceof PollTimeout) return undefined;
    throw e;
  }
}

/** Record that the update is complete, when the rules say so. */
async function finish(session: DkSession, record: UpdateRecord, running: Running): Promise<void> {
  const begun = await record.read();
  if (begun && !isKept(begun) && (await isComplete(begun, await record.card(), running, () => settledLoads(session))))
    await record.complete();
}

export async function updatePackage(input: PackageUpdateInput): Promise<PackageUpdateResult> {
  const { session, pkg, signal, check } = input;
  const record = createUpdateRecord(session);
  const to = fileHashHex(pkg.bytes);
  await record.heal();
  const { info, running } = await readRunning(session);
  await finish(session, record, running);
  const held = await record.read();
  if (held?.to === to && !input.again && didNotStart(held, await record.card(), running))
    return {
      changed: false,
      didNotStart: true,
      lines: ['This system package did not start last time. Nothing was changed.'],
    };
  const selected = await readBootSelection(session);
  let card: CardUpdateResult | undefined;
  let changed: boolean;
  // what a failed restart has to say; set by the callbacks of the activation
  const attempt = { back: false, restarted: false };
  const begin = async () => {
    attempt.back = hasWayBack(await record.begin(to, running), await record.card());
  };
  try {
    changed = await activateSystemPackage(
      session,
      {
        ...pkg,
        plan: async (facts) => {
          const actions = await pkg.plan(facts);
          // an open update to another package has card files of that one: the step runs although this package does
          const done = upToDate(await record.read(), to, running);
          return actions.length === 0 && !done ? RESTART_AGAIN : actions;
        },
      },
      {
        ...input,
        // without module support the same step is the recovery of the package
        repair: !running.support,
        restarting: async () => {
          await record.tried();
          attempt.restarted = true;
        },
        cardFiles: async () => {
          await begin();
          card = await input.updateCardFiles((paths) => record.keep(paths));
          await record.wrote(card.written);
          check();
        },
        staged: {
          put: async (onProgress) => {
            await record.requireRoom(info, pkg.bytes);
            await record.stage(pkg.bytes, running, onProgress);
          },
          verify: () => record.verifyStaged(pkg.bytes),
          commit: async () => {
            await record.swap();
            // the new files are on the card and the package is in its place: the old files of the update before go
            await record.dropBefore();
          },
        },
      },
    );
    if (changed && (await readRunning(session)).running.hash !== to) throw new PackageNotStartedError(attempt.back);
  } catch (e) {
    signal?.throwIfAborted();
    if (e instanceof FlashNeededError) return refused(e, info);
    if (e instanceof CardFilesError || e instanceof PackageNotStartedError) throw e;
    // a package that hangs gives no better answer than a timeout: the way back is named all the same
    throw attempt.restarted ? new PackageNotStartedError(attempt.back, e) : e;
  }
  await finish(session, record, (await readRunning(session)).running);
  const left = await record.read();
  const open = !!left && !isKept(left);
  const kept = left ? [open ? 'The old files are still on the card.' : KEPT] : [];
  // with no update open, the step for the package that runs: also what the update's own step does not do (moves, services that nobody needs)
  let now: CardUpdateResult | undefined;
  let failedNow: string | undefined;
  try {
    now = open ? undefined : await input.settleCardFiles?.();
  } catch (e) {
    // the update is done: its result stands, and the failure is said. A card too full for a move changed nothing of an active one
    if (!changed && !(e instanceof NoRoomForMovesError)) throw e;
    signal?.throwIfAborted();
    failedNow = `Card files: ${errorText(e).replace(/\.$/, '')}.`;
  }
  const after = [
    ...(now ? [...cardUpdateLines(now), ...restartLines(now.restartDue)] : []),
    ...(failedNow ? [failedNow] : []),
  ];
  if (!changed) {
    const lines = ['The system package is already active.', ...after, ...kept, ...savedLines(record)];
    return { changed: !!now?.written.length, lines };
  }
  const failed = notLoadedText(await session.loadStates());
  const lost = selectionLostText(selected, await readBootSelection(session));
  const lines = [
    ...(card ? cardUpdateLines(card) : []),
    ...after,
    ...[failed, lost].filter((l) => l !== undefined),
    ...kept,
  ];
  return { changed, lines: [...lines, ...savedLines(record), 'System package verified and active.'] };
}

/** The refusal, with the id of the device's image: the word that names a proven image in syspkg/cores.toml. */
const refused = (e: FlashNeededError, info: DkInfoFull): PackageUpdateResult => ({
  changed: false,
  lines: [e.message, `Image id of this device: ${info.image_id ?? 'none'}.`],
  flashNeeded: e.message,
});
