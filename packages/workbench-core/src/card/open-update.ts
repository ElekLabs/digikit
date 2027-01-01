// Whether an update keeps old files on the card: its record is there. Then an operation that brings no system package takes nothing from the card:
// it replaces, moves and deletes no file that the update or its way back may need. update-state.ts holds the rules of the record.
import { hasCap, type DkInfoFull, type DkSession } from '@digi/dk-session';

export const RECORD_PATH = 'digikit/update';

/** The words for a person who asked for what an open update holds back. */
export const OPEN_UPDATE_TEXT = 'An update is not complete. Update again, or put the old system package back.';

/** One LIST. */
export async function updateOpen(s: DkSession, info: DkInfoFull): Promise<boolean> {
  const files = await s.list(hasCap(info, 'FOLDERS') ? RECORD_PATH : undefined);
  return files.some((e) => e.path === RECORD_PATH);
}
