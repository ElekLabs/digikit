// Remove Old Files: the user keeps the package that runs, although the update did not end by itself. It is the only removal of old files that does
// not wait for the new package and its modules to work.
import type { DkSession } from '@digi/dk-session';
import { readRunning } from './running-package.ts';
import { createUpdateRecord, savedLines } from './update-record.ts';
import { choices } from './update-state.ts';

export async function removeOldFiles({ session }: { session: DkSession }): Promise<{ lines: string[] }> {
  const record = createUpdateRecord(session);
  await record.heal();
  const { running } = await readRunning(session);
  if (!choices(await record.read(), await record.card(), running).remove)
    throw new Error('There are no old files to remove. Nothing was changed.');
  await record.confirm();
  await record.clear();
  return { lines: ['The old files are removed.', ...savedLines(record)] };
}
