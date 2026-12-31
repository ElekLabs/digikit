// The way back from a new system package that did not start: the copy of the old one (package-backup.ts) goes to the card again, the files first,
// then the package, one restart. Safe to run again.
import { fileHashHex, hasCap, type DkSession } from '@digi/dk-session';
import { requireCardFile } from '../modules/card-store.ts';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { Emit } from '../modules/transfer-types.ts';
import { activateSystemPackage } from '../runtime/activate-system-package.ts';
import { storedAs, writeCardFiles } from './card-update.ts';
import type { CopiedFile, PackageBackup } from './package-backup.ts';
import type { Activation } from './package-update.ts';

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
  for (const f of files.filter((file) => canBeWritten(reader, file))) {
    const listed = (await session.list(hasCap(info, 'FOLDERS') ? f.path : undefined)).find((e) => e.path === f.path);
    if (listed?.size !== f.bytes.length || listed.hash !== fileHashHex(f.bytes) || !(await storedAs(session, f)))
      out.push(f);
  }
  return out;
}

/** Put the old package and its files back. Safe to run again: a file that the card gives back with the bytes is not written. */
export async function restorePackage(input: PackageRestoreInput): Promise<void> {
  const { session, reader, backup, check, signal, emit } = input;
  const info = await session.probe((q) => session.info(q), true);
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
