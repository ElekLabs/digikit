// Remove Old Files: the user keeps the package that runs and gives up the way back, after a complete update or one that did not end by itself.
import type { DkSession } from '@digi/dk-session';
import { readRunning } from './running-package.ts';
import { createUpdateRecord, savedLines } from './update-record.ts';
import { choices } from './update-state.ts';

export async function removeOldFiles({ session }: { session: DkSession }): Promise<{ lines: string[] }> {
  const record = createUpdateRecord(session);
  await record.heal();
  const { running } = await readRunning(session);
  const begun = await record.read();
  if (!begun) throw new Error('There are no old files to remove. Nothing was changed.');
  if (!choices(begun, await record.card(), running).remove)
    throw new Error('The old files are kept: the new system package does not run. Nothing was changed.');
  await record.clear({ keep: true });
  return {
    lines: ['The old files are removed. The old system package cannot be put back after this.', ...savedLines(record)],
  };
}
