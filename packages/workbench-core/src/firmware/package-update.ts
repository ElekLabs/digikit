// The update without a flash, one step that can be run again after any stop, and the way back. The same step for the Transfer page (desktop app and
// site) and for `wb transfer update`.
//
// The order: the install rule (the planner of the package), the copy of the old package and of the files to be replaced (package-backup.ts), the card
// files (card-update.ts), the package, verified, one restart. The boot selection is not written.
//
// The way back is the same activation with the copy: the files, then the old package, one restart.
import { fileHashHex, hasCap, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import { isDamagedRead, readStoreFile, requireCardFile } from '../modules/card-store.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { Emit } from '../modules/transfer-types.ts';
import {
  activateSystemPackage,
  type SystemPackage,
  type SystemPackageAction,
} from '../runtime/activate-system-package.ts';
import { moduleSupport, packageNotCurrent, SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import { notLoadedText, readBootSelection, selectionLostText } from '../transfer/boot-selection.ts';
import { cardUpdateLines, storedAs, writeCardFiles, type CardUpdateResult } from './card-update.ts';
import type { CopiedFile, PackageBackup } from './package-backup.ts';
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

type Activation = Pick<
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

/** The card's system package; undefined when there is none. */
async function cardPackage(session: DkSession): Promise<Uint8Array | undefined> {
  const prefix = hasCap(await session.info(), 'FOLDERS') ? SYSTEM_PACKAGE_PATH : undefined;
  const held = (await session.list(prefix)).some((e) => e.path === SYSTEM_PACKAGE_PATH);
  return held ? readStoreFile(session, SYSTEM_PACKAGE_PATH) : undefined;
}

async function keepCopy(input: PackageUpdateInput, info: DkInfoFull, paths: string[]): Promise<void> {
  const { session, pkg, backup } = input;
  const old = await cardPackage(session);
  if (!old) return;
  // the new package is on the card already: it is no way back, and a copy from before this run stays as it is
  if (fileHashHex(old) === fileHashHex(pkg.bytes) && !(await backup.read(info))) return;
  const files = [];
  for (const path of paths) {
    try {
      files.push({ path, bytes: await readStoreFile(session, path) });
    } catch (e) {
      // a file that the card cannot give back is no part of the way back, and it must not stop the update
      if (!isDamagedRead(e)) throw e;
    }
  }
  await backup.keep(info, old, files);
}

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
              if (runs) await keepCopy(input, info, paths);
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

export interface PackageRestoreInput extends Activation {
  session: DkSession;
  reader: HeaderReader;
  backup: PackageBackup;
  emit?: Emit;
}

/** Whether `file` can be a card file: a cut one of the old release is not written back. */
function canBeWritten(reader: HeaderReader, file: CopiedFile): boolean {
  try {
    requireCardFile(reader, file.path, file.bytes);
    return true;
  } catch {
    return false;
  }
}

/** The files of the copy that the card does not give back with these bytes. */
async function filesToWrite(session: DkSession, reader: HeaderReader, files: CopiedFile[]): Promise<CopiedFile[]> {
  const info = await session.info();
  const out = [];
  for (const f of files.filter((f) => canBeWritten(reader, f))) {
    const listed = (await session.list(hasCap(info, 'FOLDERS') ? f.path : undefined)).find((e) => e.path === f.path);
    if (listed?.size !== f.bytes.length || listed.hash !== fileHashHex(f.bytes) || !(await storedAs(session, f)))
      out.push(f);
  }
  return out;
}

/** Put the old package and its files back. Safe to run again: a file that the card gives back with the bytes is not written. */
export async function restorePackage(input: PackageRestoreInput): Promise<void> {
  const { session, reader, backup, check, signal, emit } = input;
  const info = await readInfo(session);
  const copy = await backup.read(info);
  if (!copy) throw new Error('There is no copy of an old system package for this device. Nothing was changed.');
  await activateSystemPackage(
    session,
    {
      runtime: info.runtime,
      bytes: copy.package,
      // the old package ran on this core, so the install rule is not asked
      plan: async ({ moduleSupport: runs }) => [
        'put',
        'verify',
        'restart',
        ...(runs ? (['wait_for_boot'] as const) : []),
        'confirm_support',
      ],
    },
    {
      ...input,
      beforeWrite: async () => {
        await writeCardFiles({
          session,
          reader,
          writes: (await filesToWrite(session, reader, copy.files)).map((f) => ({ id: f.path, ...f })),
          check: () => {
            signal?.throwIfAborted();
            check();
          },
          emit,
        });
      },
    },
  );
  await backup.release(info);
}

export interface PackageOffer {
  /** Install System Package: no module support, another package on the card, or an update that is not finished. */
  install: boolean;
  /** Put Old Package Back: there is a copy and the card's package gives no module support. */
  back: boolean;
}

export async function packageOffer(
  session: DkSession,
  pkg: Pick<SystemPackage, 'bytes'>,
  backup: PackageBackup,
): Promise<PackageOffer> {
  const info = await session.info();
  const runs = await moduleSupport(info, () => session.modules());
  const pending = !!(await backup.read(info));
  return {
    install: !runs || pending || (await packageNotCurrent(session, info, pkg)),
    back: !runs && pending,
  };
}
