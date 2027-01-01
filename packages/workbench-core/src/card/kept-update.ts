// The record of the update that the card keeps, and its state: none, open or complete. An open update holds the card for every operation that brings
// no system package. The rules of the update itself are in firmware/update-state.ts.
import { DkError, hasCap, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';
import { readStoreFile } from './read.ts';

/** One path of the card that an update changes. */
export interface Entry {
  /** The file that was there before. It is kept until the new one works. */
  old?: string;
  /** The files that an update wrote or brought there. */
  ours: string[];
  /** The file that stood there when the card step ended, or when the user said to remove the old ones: it takes the place of `old`. */
  placed?: string;
}

/** A module file that digikit moved (`placement.ts`). Written before the move, so it says nothing while the file is still at `from`. */
export interface Moved {
  from: string;
  to: string;
}

/** The record of an update that has begun. The system package is the entry at its path; its `old` is the way back. */
export interface Begun {
  /** The content hash (as LIST gives it) of the system package that the update brings. */
  to: string;
  /** The last package that a restart was asked for. */
  tried?: string;
  files: Record<string, Entry>;
  /** The update is complete: the old files are kept for the way back. Else it is open. */
  complete?: true;
  /** The old files are in the second folder: the update before this one has the first. */
  second?: true;
  /** The complete update that this one takes the place of, while its old files are on the card. It is kept in a record of its own (`BEFORE_PATH`). */
  before?: Begun;
  /** The core of the device when the old package ran on it (`Running.core`). */
  core?: string;
  /** The modules, services and port files as the card step left them (`cardFiles`). */
  left?: Record<string, string>;
  /** The moves since the card step, in their order. The way back follows them (firmware/followed-moves.ts). */
  moves?: Moved[];
  /** The way back of this complete update has begun. Not written: the record says it by its name (`BACK_PATH`). */
  back?: true;
}

export const RECORD_PATH = 'digikit/update';
/** The record of `Begun.before`. A way back takes the newer record away by a delete and a rename, which a full card allows. */
export const BEFORE_PATH = 'digikit/update-before';
/** The record of a complete update once its way back has begun: renamed before the first step, which a full card allows. */
export const BACK_PATH = 'digikit/update-back';
/** The new system package, until it takes the live path. */
export const STAGED_PACKAGE = 'digikit/update-new/system.dksp';
export const OLD_FOLDERS = ['digikit/update-old/', 'digikit/update-old-2/'] as const;

/** The folder of the old files of an update. */
export const oldFolder = (begun: Begun | undefined): string => OLD_FOLDERS[begun?.second ? 1 : 0];

/** The record as it was read: from `BACK_PATH` or not, with the record of `BEFORE_PATH`. */
export function recordOf(held: Begun, before: Begun | undefined, back: boolean): Begun {
  if (back) return { ...held, back };
  // the same folder: a copy from a stop before the newer record was written
  return before && !held.complete && !before.second !== !held.second ? { ...held, before } : held;
}

const readAt = async (s: DkSession, path: string) =>
  JSON.parse(new TextDecoder().decode(await readStoreFile(s, path))) as Begun;

/** The one writer of a record. `before` and `back` are not written: the names of the files say them. */
export const writeRecord = (s: DkSession, path: string, begun: Begun) =>
  s.put(path, new TextEncoder().encode(JSON.stringify({ ...begun, before: undefined, back: undefined })));

/** The record on the card, whose files `card` lists. Undefined: there is none. */
export async function readRecord(s: DkSession, card: ReadonlyMap<string, string>): Promise<Begun | undefined> {
  const before = card.has(BEFORE_PATH) ? await readAt(s, BEFORE_PATH) : undefined;
  const path = [RECORD_PATH, BACK_PATH].find((p) => card.has(p));
  // a stop between the two steps of `abandon` leaves only the record of before
  return path ? recordOf(await readAt(s, path), before, path === BACK_PATH) : before;
}

/** The card is too full to note a move, so nothing was changed. Only a card with a kept update takes a note. */
export class NoRoomForMovesError extends Error {
  override name = 'NoRoomForMovesError';
  constructor(cause: unknown) {
    super('Not enough card space to move the module files. Nothing was changed. Remove Old Files gives more room.', {
      cause,
    });
  }
}

/**
 * Write the moves down in each record on the card, before the selection is written and any file is renamed; so a refusal changes nothing. With no
 * record, nothing is written.
 */
export async function noteMoves(s: DkSession, moves: readonly Moved[]): Promise<void> {
  const card = new Set((await s.list()).map((e) => e.path));
  for (const path of [RECORD_PATH, BEFORE_PATH, BACK_PATH].filter((p) => card.has(p))) {
    const held = await readAt(s, path);
    const earlier = (held.moves ?? []).filter((m) => !moves.some((n) => n.from === m.from));
    try {
      await writeRecord(s, path, { ...held, moves: [...earlier, ...moves] });
    } catch (e) {
      if (!(e instanceof DkError && e.status === 'E_FULL')) throw e;
      throw new NoRoomForMovesError(e);
    }
  }
}

/** Whether the old files of a complete update are still kept as it left them: a way back of it that has begun says so in the record. */
export const isKept = (begun: Begun): boolean => !!begun.complete && !begun.back;

/**
 * The update that the user sees, without a step that has changed nothing yet:
 * - a way back takes the package first: while the new one is in its place and was never moved aside, the complete update is as it was;
 * - a new update over a complete one that has not yet kept a file or brought its package leaves the complete one standing.
 */
export function standing(begun: Begun | undefined, card: ReadonlyMap<string, string>): Begun | undefined {
  if (begun?.back && card.get(SYSTEM_PACKAGE_PATH) === begun.to && card.get(STAGED_PACKAGE) !== begun.to)
    return { ...begun, back: undefined };
  if (!begun?.before || card.get(SYSTEM_PACKAGE_PATH) === begun.to) return begun;
  return [...card.keys()].some((p) => p.startsWith(oldFolder(begun))) ? begun : begun.before;
}

export type UpdatePhase = 'none' | 'open' | 'complete';

/** A way back that has begun is open: its old files are still needed. */
export function updatePhase(record: Begun | undefined, card: ReadonlyMap<string, string>): UpdatePhase {
  const held = standing(record, card);
  if (!held) return 'none';
  return isKept(held) ? 'complete' : 'open';
}

/** The state of the update on the card. With no record, one LIST. */
export async function readUpdatePhase(s: DkSession, info: DkInfoFull): Promise<UpdatePhase> {
  // every record has this start
  const found = await s.list(hasCap(info, 'FOLDERS') ? RECORD_PATH : undefined);
  if (!found.some((e) => [RECORD_PATH, BEFORE_PATH, BACK_PATH].includes(e.path))) return 'none';
  const card = new Map((await s.list()).map((e) => [e.path, e.hash] as const));
  return updatePhase(await readRecord(s, card), card);
}

/** The words for a person who asked for what an open update holds back: every way out, by the names of the buttons of the Transfer page. */
export const OPEN_UPDATE_TEXT =
  'An update is not complete. Press Install System Package, Put Old System Package Back or Remove Old Files.';
