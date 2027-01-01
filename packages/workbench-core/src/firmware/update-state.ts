// The rules of the update without a flash, all of them here and pure: what the record says, what the card holds, what runs and what has loaded go in;
// a state, an offer or a list of moves comes out. update-record.ts reads the card and does the moves. The rules are in
// docs/design/update-without-flash.md:
//   A. A file is deleted only when the record names it and the file that takes its place is on the card. Any other file is saved under another name.
//   B. In an open update a kept file whose place is empty goes back before anything else.
//   C. An update is complete when the new package runs and the selected modules have loaded. Its old files stay until the next update has its
//      new files on the card, or the user removes them.
//   D. The old package is one that has run.
import { MODULES_FOLDER, PORTS_FOLDER, SERVICES_FOLDER } from '../card/paths.ts';
import { SYSTEM_PACKAGE_PATH as PACKAGE } from '../runtime/system-package.ts';
import { createCardMoves, type Card, type Move } from './card-moves.ts';

/** One path of the card that an update changes. */
export interface Entry {
  /** The file that was there before. It is kept until the new one works. */
  old?: string;
  /** The files that an update wrote or brought there. */
  ours: string[];
  /** The file that stood there when the card step ended, or when the user said to remove the old ones: it takes the place of `old`. */
  placed?: string;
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
  /** The way back of this complete update has begun. Not written: the record says it by its name (`BACK_PATH`). */
  back?: true;
}

export const RECORD_PATH = 'digikit/update';
/** The record of `Begun.before`. A way back takes the newer record away by a delete and a rename, which a full card allows. */
export const BEFORE_PATH = 'digikit/update-before';
/** The record of a complete update once its way back has begun: renamed before the first step, which a full card allows. */
export const BACK_PATH = 'digikit/update-back';

/** The record as it was read: from `BACK_PATH` or not, with the record of `BEFORE_PATH`. */
export function recordOf(held: Begun, before: Begun | undefined, back: boolean): Begun {
  if (back) return { ...held, back };
  // the same folder: a copy from a stop before the newer record was written
  return before && !held.complete && !before.second !== !held.second ? { ...held, before } : held;
}

/** The modules, services and port files of the card: what the user, or anyone else, can change between an update and the way back. */
export const cardFiles = (card: Card): Map<string, string> =>
  new Map(
    [...card].filter(([path]) => [MODULES_FOLDER, SERVICES_FOLDER, PORTS_FOLDER].some((f) => path.startsWith(f))),
  );

/** Whether the complete update that `begun` was to replace still has its old package, so that it can be the state again. */
export const givesBack = (begun: Begun, card: Card): boolean =>
  !!begun.before && card.has(oldPath(begun.before, PACKAGE));

/** Whether the step of an update to `to` has nothing to finish: the package runs and no open update is to another one. */
export const upToDate = (held: Begun | undefined, to: string, running: Running): boolean =>
  running.hash === to && (!held || isKept(held) || held.to === to);
/** The new system package, until it takes the live path. */
export const STAGED_PACKAGE = 'digikit/update-new/system.dksp';
const OLD_FOLDERS = ['digikit/update-old/', 'digikit/update-old-2/'] as const;
export const STAGED_FOLDER = 'digikit/update-new/';
const NEW = STAGED_FOLDER;
/** Whether a folder is one of an update's: nothing stays of them when it has ended. */
export const isUpdateFolder = (path: string): boolean => path.startsWith('digikit/update-');
const name = (path: string): string => (path === PACKAGE ? 'system.dksp' : path);
const placeOf = (kept: string): string => (kept === 'system.dksp' ? PACKAGE : kept);
/** The folder of the old files of an update. */
export const oldFolder = (begun: Begun | undefined): string => OLD_FOLDERS[begun?.second ? 1 : 0];
/** Where the old file of `path` is kept. */
export const oldPath = (begun: Begun | undefined, path: string): string => `${oldFolder(begun)}${name(path)}`;
const newPath = (path: string): string => `${NEW}${name(path)}`;

/** What the device runs: undefined `hash` for a package that does not say, `support` false for a core without a package. */
export interface Running {
  support: boolean;
  hash?: string;
  /** The name of the flashed core, or the id of its image. */
  core?: string;
}

/** A package too old to say its hash was started from the file on the card, as far as anyone can tell. */
const runningHash = (card: Card, running: Running): string | undefined =>
  running.hash ?? (running.support ? card.get(PACKAGE) : undefined);

const oldPackage = (begun: Begun | undefined): string | undefined => begun?.files[PACKAGE]?.old;

/** Whether the old files of a complete update are still kept as it left them: a way back of it that has begun says so in the record. */
export const isKept = (begun: Begun): boolean => !!begun.complete && !begun.back;

/**
 * The update that the user sees, without a step that has changed nothing yet:
 * - a way back takes the package first: while the new one is in its place and was never moved aside, the complete update is as it was;
 * - a new update over a complete one that has not yet kept a file or brought its package leaves the complete one standing.
 */
export function standing(begun: Begun | undefined, card: Card): Begun | undefined {
  if (begun?.back && card.get(PACKAGE) === begun.to && card.get(STAGED_PACKAGE) !== begun.to)
    return { ...begun, back: undefined };
  if (!begun?.before || card.get(PACKAGE) === begun.to) return begun;
  return [...card.keys()].some((p) => p.startsWith(oldFolder(begun))) ? begun : begun.before;
}

const onCard = (begun: Begun, card: Card, hash: string | undefined): boolean =>
  hash !== undefined && (card.get(PACKAGE) === hash || card.get(oldPath(begun, PACKAGE)) === hash);

/**
 * C: whether the update is complete. The new one runs only when the running package reports the hash that the record names (no report is
 * "not known") and lies on the live path: a way back that stopped has moved it. `loads` is read only then; undefined: a module did not finish
 * loading.
 */
export async function isComplete(
  begun: Begun,
  card: Card,
  running: Running,
  loads: () => Promise<readonly { result: number }[] | undefined>,
): Promise<boolean> {
  const runs = running.hash === begun.to && card.get(PACKAGE) === begun.to;
  return runs && !!(await loads())?.every((m) => m.result === 0);
}

/** A restart for the new package was asked, and the device runs no package although the new one lies there. */
export const didNotStart = (begun: Begun, card: Card, running: Running): boolean =>
  !running.support && begun.tried === begun.to && card.get(PACKAGE) === begun.to;

export const hasWayBack = (begun: Begun, card: Card): boolean =>
  begun.to !== oldPackage(begun) && onCard(begun, card, oldPackage(begun));

/** What a user can do about an update that is on the card. */
export function choices(begun: Begun | undefined, card: Card, running: Running) {
  if (!begun) return { complete: false, incomplete: false, back: false, remove: false, failed: false };
  const complete = isKept(begun);
  return {
    complete,
    incomplete: !complete && running.hash !== begun.to,
    back: hasWayBack(begun, card),
    // a package that says it is not the old one runs from the card: the user can keep it
    remove: running.hash !== undefined && running.hash !== oldPackage(begun) && running.hash === card.get(PACKAGE),
    failed: didNotStart(begun, card, running),
  };
}

/**
 * Whether an update to `to` takes the place of a complete one: the running package says which it is, lies on the card to be kept, and is not the one
 * that is brought. Else the complete record is opened again, and its old package stays. A package that does not say its hash may be another file than
 * the one on the card, which never ran.
 */
export function replaces(held: Begun | undefined, to: string, card: Card, running: Running): boolean {
  const now = running.hash;
  return !!held && isKept(held) && now !== undefined && now !== to && card.get(PACKAGE) === now;
}

/**
 * The record of an update to `to`, from its first change of the card. The old package of an open update stays the way back while it is on the card;
 * else it is what runs.
 */
export function beginRecord(held: Begun | undefined, to: string, card: Card, running: Running): Begun {
  if (held && replaces(held, to, card, running)) {
    const files = { [PACKAGE]: { old: running.hash, ours: [to] } };
    return { to, files, core: running.core, ...(!held.second && { second: true }), before: held };
  }
  const kept = oldPackage(held);
  const stays = !!held && onCard(held, card, kept);
  const old = stays ? kept : runningHash(card, running);
  const ours = [...new Set([...(held?.files[PACKAGE]?.ours ?? []), to])];
  // `left` is what one update left: a later one writes its own
  const { complete, back: _, left, ...open } = held ?? {};
  const core = stays ? held.core : running.core;
  const goesOn = !complete && held?.to === to;
  return {
    ...open,
    to,
    tried: held?.tried,
    core,
    ...(goesOn && left && { left }),
    files: { ...held?.files, [PACKAGE]: { old, ours } },
  };
}

/** A complete record that the upload of the package `to` is noted in, so that the file is known as ours. It stays complete. */
export function stagedRecord(begun: Begun, to: string): Begun {
  const entry = begun.files[PACKAGE]!;
  return { ...begun, files: { ...begun.files, [PACKAGE]: { ...entry, ours: [...new Set([...entry.ours, to])] } } };
}

/**
 * B: each kept file whose place is empty goes back. A complete update has none to give: there the user emptied the place.
 */
export function healMoves(begun: Begun | undefined, card: Card): Move[] {
  if (begun && isKept(begun)) return [];
  const folder = oldFolder(begun);
  const moves = createCardMoves(card);
  for (const path of card.keys()) {
    if (!path.startsWith(folder)) continue;
    const place = placeOf(path.slice(folder.length));
    if (moves.at(place) === undefined) moves.rename(path, place);
  }
  return [...moves.list()];
}

/** The places of the card files that were emptied after a complete update and whose old file is kept. */
export function emptied(begun: Begun, card: Card): string[] {
  if (!isKept(begun)) return [];
  return Object.keys(begun.files).filter(
    (path) => path !== PACKAGE && !card.has(path) && card.has(oldPath(begun, path)),
  );
}

/**
 * Before a complete update is opened again: what was deleted since is saved, so that rule B does not bring it back. `of`: which places; a way back
 * puts the services and port files back, because the old version needs them.
 */
export function reopenMoves(begun: Begun, card: Card, of: (path: string) => boolean = () => true): Move[] {
  const moves = createCardMoves(card);
  for (const path of emptied(begun, card).filter(of)) moves.save(oldPath(begun, path), name(path));
  return [...moves.list()];
}

/** Before the card files at `paths` are written: keep each file that is not ours; save the one that is in the way of a file already kept. */
export function keepStep(begun: Begun, paths: readonly string[], card: Card): { begun: Begun; moves: Move[] } {
  const files = { ...begun.files };
  const moves = createCardMoves(card);
  for (const path of paths) {
    const there = card.get(path);
    const entry = files[path] ?? { ours: [] };
    // a file of an update is written over: its place is taken by the next one
    if (there === undefined || entry.ours.includes(there)) continue;
    const old = oldPath(begun, path);
    if (moves.at(old) !== undefined && moves.at(old) !== entry.old) moves.save(old, name(path));
    if (moves.at(old) !== undefined) moves.save(path, name(path));
    else {
      moves.rename(path, old);
      files[path] = { ...entry, old: there };
    }
  }
  return { begun: { ...begun, files }, moves: [...moves.list()] };
}

/** The files that stand at the paths of the record now take the places of the old ones. */
export function placed(begun: Begun, card: Card): Begun {
  const files: Begun['files'] = {};
  for (const [path, entry] of Object.entries(begun.files)) files[path] = { ...entry, placed: card.get(path) };
  return { ...begun, files };
}

/** After the card step: what it wrote is ours. */
export function wroteRecord(begun: Begun, written: readonly string[], card: Card): Begun {
  const files = { ...begun.files };
  for (const path of written) {
    const entry = files[path] ?? { ours: [] };
    files[path] = { ...entry, ours: [...new Set([...entry.ours, card.get(path)!])] };
  }
  const system = begun.files[PACKAGE]!;
  // a later run of the step adds only what it wrote: what someone else changed in between stays a change
  const now = cardFiles(card);
  const left = begun.left
    ? { ...begun.left, ...Object.fromEntries(written.filter((p) => now.has(p)).map((p) => [p, now.get(p)!])) }
    : Object.fromEntries(now);
  return { ...begun, left, files: { ...placed({ ...begun, files }, card).files, [PACKAGE]: system } };
}

/** The staged path, free for the new package `to`. */
export function stageMoves(begun: Begun, to: string, card: Card): Move[] {
  const moves = createCardMoves(card);
  const there = card.get(STAGED_PACKAGE);
  if (there !== undefined && there !== to && !begun.files[PACKAGE]!.ours.includes(there))
    moves.save(STAGED_PACKAGE, 'system.dksp');
  return [...moves.list()];
}

/** The staged package to the live path. The old one is kept. */
export function swapMoves(begun: Begun | undefined, card: Card): Move[] {
  const moves = createCardMoves(card);
  const live = card.get(PACKAGE);
  const old = oldPath(begun, PACKAGE);
  const entry = begun?.files[PACKAGE];
  if (live !== undefined) {
    if (live === entry?.old) {
      if (moves.at(old) !== undefined && moves.at(old) !== live) moves.save(old, name(PACKAGE));
      if (moves.at(old) === undefined) moves.rename(PACKAGE, old);
      else moves.delete(PACKAGE);
    } else if (entry?.ours.includes(live)) moves.delete(PACKAGE);
    else moves.save(PACKAGE, name(PACKAGE));
  }
  moves.rename(STAGED_PACKAGE, PACKAGE);
  return [...moves.list()];
}

/** The way back: the system package first, because it starts the device; then each card file on its own, so one failure stops no other. */
export function wayBackMoves(begun: Begun, card: Card): { package: Move[]; files: { path: string; moves: Move[] }[] } {
  const back = (path: string): Move[] => {
    const moves = createCardMoves(card);
    const old = oldPath(begun, path);
    const there = card.get(path);
    if (!card.has(old) || there === card.get(old)) return [];
    if (there !== undefined) {
      if (begun.files[path]?.ours.includes(there) && !card.has(newPath(path))) moves.rename(path, newPath(path));
      else moves.save(path, name(path));
    }
    moves.rename(old, path);
    return [...moves.list()];
  };
  return {
    package: card.get(PACKAGE) === oldPackage(begun) ? [] : back(PACKAGE),
    files: Object.keys(begun.files)
      .filter((path) => path !== PACKAGE)
      .map((path) => ({ path, moves: back(path) }))
      .filter((f) => f.moves.length > 0),
  };
}

/** The folders of an update that hold files: both of the old ones and the new one. */
export const ALL_FOLDERS: readonly string[] = [...OLD_FOLDERS, NEW];

const within = (card: Card, folders: readonly string[]) =>
  [...card.keys()].flatMap((path) => {
    const folder = folders.find((f) => path.startsWith(f));
    return folder ? [{ path, kept: folder !== NEW, place: placeOf(path.slice(folder.length)) }] : [];
  });

/** The paths whose file `cleanupMoves` counts on: the caller reads them from the card before it believes the listing. */
export const takenPlaces = (card: Card, folders: readonly string[]): string[] =>
  within(card, folders).flatMap(({ place }) => (card.has(place) ? [place] : []));

/**
 * What is left of an update in `folders`: deleted where rule A allows it, else saved. The system package goes first, so that no way back is offered
 * once any old file is gone. The record is changed after all of them.
 */
export function cleanupMoves(begun: Begun, card: Card, folders: readonly string[] = ALL_FOLDERS): Move[] {
  const moves = createCardMoves(card);
  const system = (p: string) => (p.endsWith('/system.dksp') ? 0 : 1);
  for (const { path, kept, place } of within(card, folders).toSorted((a, b) => system(a.path) - system(b.path))) {
    const entry = begun.files[place];
    const hash = card.get(path)!;
    const there = card.get(place);
    const taken = there !== undefined && (there === entry?.placed || !!entry?.ours.includes(there));
    const ours = kept ? hash === entry?.old && taken : !!entry?.ours.includes(hash) && there !== undefined;
    // a second copy of the file in place loses nothing
    if (ours || hash === there) moves.delete(path);
    else moves.save(path, name(place));
  }
  return [...moves.list()];
}
