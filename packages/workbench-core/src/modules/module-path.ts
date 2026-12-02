// The store path of a module: the one rule of Transfer, kept apart from the transfer client so that the test helpers that
// need only the path do not pull the client (and its edits) into every device test.
import { DkError } from '@digi/dk-session';

export type Group = 'Machines' | 'Effects' | 'Filters' | 'LFO shapes' | 'Tools' | 'Services';

/** The folder of each kind of module under `modules/` (docs/design/taxonomy.md, "Card layout"). */
export const KIND_FOLDER: Record<Exclude<Group, 'Services'>, string> = {
  Machines: 'machine',
  Effects: 'fx',
  Filters: 'filter',
  'LFO shapes': 'lfo-shape',
  Tools: 'tool',
};

/** The longest module id: the module name the runtime keeps in 32 bytes, NUL included (`NAME_MAX` of the module header). */
export const MODULE_ID_LIMIT = 31;
/** The longest path of a selection entry: `SEL_PATH` is 56 bytes with the NUL (`gen_abi.rs`). */
export const SELECTION_PATH_LIMIT = 55;

/** The store path of a module: `modules/<kind>/<author>-<name>.dkm`, the file name the module id with "/" as "-". The kind is the group Transfer shows the module in (its records). A test may give its own `fileName`.
 * Throws a `request` error when the id is longer than 31 bytes or the path longer than 55 characters (a selection entry holds no more). */
export function modulePath(id: string, group: Group = 'Tools', fileName: string = id.replace(/\//g, '-')): string {
  const bytes = new TextEncoder().encode(id).length;
  if (bytes > MODULE_ID_LIMIT)
    throw new DkError({
      error: `the module id "${id}" is ${bytes} bytes; an id may have at most ${MODULE_ID_LIMIT}`,
      kind: 'request',
    });
  const path = `modules/${KIND_FOLDER[group === 'Services' ? 'Tools' : group]}/${fileName}.dkm`;
  if (path.length > SELECTION_PATH_LIMIT)
    throw new DkError({
      error: `the store path ${path} is ${path.length} characters; a selection entry holds at most ${SELECTION_PATH_LIMIT}: shorten the module id`,
      kind: 'request',
    });
  return path;
}
