// The rules of the update without a flash, all of them here and pure: what the record says, what the card holds, what runs and what has loaded go in;
// a state, an offer or a list of moves comes out. update-record.ts reads the card and does the moves. The rules are in
// docs/design/update-without-flash.md:
//   A. A file is deleted only when the record names it and the file that takes its place is on the card. Any other file is saved under another name.
//   B. A kept file whose place is empty goes back before anything else.
//   C. Old files go when the new package runs and the selected modules have loaded, or when the user says so.
//   D. The old package is one that has run.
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
}

export const RECORD_PATH = 'digikit/update';
/** The new system package, until it takes the live path. */
export const STAGED_PACKAGE = 'digikit/update-new/system.dksp';
const OLD = 'digikit/update-old/';
const NEW = 'digikit/update-new/';
/** Whether a folder is one of an update's: nothing stays of them when it has ended. */
export const isUpdateFolder = (path: string): boolean => path.startsWith('digikit/update-');
const name = (path: string): string => (path === PACKAGE ? 'system.dksp' : path);
const placeOf = (kept: string): string => (kept === 'system.dksp' ? PACKAGE : kept);
/** Whether an update keeps old files on the card: then only its own steps replace a card file. */
export const updateOpen = (card: Card): boolean => card.has(RECORD_PATH);
/** Where the old file of `path` is kept. */
export const oldPath = (path: string): string => `${OLD}${name(path)}`;
const newPath = (path: string): string => `${NEW}${name(path)}`;

/** What the device runs: undefined `hash` for a package that does not say, `support` false for a core without a package. */
export interface Running {
  support: boolean;
  hash?: string;
}

/** A package too old to say its hash was started from the file on the card, as far as anyone can tell. */
const runningHash = (card: Card, running: Running): string | undefined =>
  running.hash ?? (running.support ? card.get(PACKAGE) : undefined);

const oldPackage = (begun: Begun | undefined): string | undefined => begun?.files[PACKAGE]?.old;

const onCard = (card: Card, hash: string | undefined): boolean =>
  hash !== undefined && (card.get(PACKAGE) === hash || card.get(oldPath(PACKAGE)) === hash);

/**
 * C: whether the old files go by themselves. The new one runs only when the running package reports the hash that the record names (no report is
 * "not known") and lies on the live path: a way back that stopped has moved it. `loads` is read only then; undefined: a module did not finish
 * loading.
 */
export async function oldFilesMayGo(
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
  begun.to !== oldPackage(begun) && onCard(card, oldPackage(begun));

/** What a user can do about an update that is on the card. */
export function choices(begun: Begun | undefined, card: Card, running: Running) {
  if (!begun) return { incomplete: false, back: false, remove: false, failed: false };
  return {
    incomplete: running.hash !== begun.to,
    back: hasWayBack(begun, card),
    // a package that says it is not the old one runs from the card: the user can keep it
    remove: running.hash !== undefined && running.hash !== oldPackage(begun) && running.hash === card.get(PACKAGE),
    failed: didNotStart(begun, card, running),
  };
}

/** The record of an update to `to`. The old package of an open update stays the way back while it is on the card; else it is what runs. */
export function beginRecord(held: Begun | undefined, to: string, card: Card, running: Running): Begun {
  const kept = oldPackage(held);
  const old = onCard(card, kept) ? kept : runningHash(card, running);
  const ours = [...new Set([...(held?.files[PACKAGE]?.ours ?? []), to])];
  return { to, tried: held?.tried, files: { ...held?.files, [PACKAGE]: { old, ours } } };
}

/** B: each kept file whose place is empty goes back. */
export function healMoves(card: Card): Move[] {
  const moves = createCardMoves(card);
  for (const path of card.keys()) {
    if (!path.startsWith(OLD)) continue;
    const place = placeOf(path.slice(OLD.length));
    if (moves.at(place) === undefined) moves.rename(path, place);
  }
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
    const old = oldPath(path);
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
  return { ...begun, files: { ...placed({ ...begun, files }, card).files, [PACKAGE]: system } };
}

/** The staged path, free for the new package. */
export function stageMoves(begun: Begun, card: Card): Move[] {
  const moves = createCardMoves(card);
  const there = card.get(STAGED_PACKAGE);
  if (there !== undefined && !begun.files[PACKAGE]!.ours.includes(there)) moves.save(STAGED_PACKAGE, 'system.dksp');
  return [...moves.list()];
}

/** The staged package to the live path. The old one is kept. */
export function swapMoves(begun: Begun | undefined, card: Card): Move[] {
  const moves = createCardMoves(card);
  const live = card.get(PACKAGE);
  const old = oldPath(PACKAGE);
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
    const old = oldPath(path);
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

/** The paths whose file `cleanupMoves` counts on: the caller reads them from the card before it believes the listing. */
export const takenPlaces = (card: Card): string[] =>
  [...card.keys()].flatMap((path) => {
    const folder = [OLD, NEW].find((f) => path.startsWith(f));
    const place = folder && placeOf(path.slice(folder.length));
    return place && card.has(place) ? [place] : [];
  });

/**
 * What is left of an update: deleted where rule A allows it, else saved. The system package goes first, so that no way back is offered once any old
 * file is gone. The record is removed after all of them.
 */
export function cleanupMoves(begun: Begun, card: Card): Move[] {
  const moves = createCardMoves(card);
  const left = [...card.keys()].filter((p) => p.startsWith(OLD) || p.startsWith(NEW));
  const system = (p: string) => (p.endsWith('/system.dksp') ? 0 : 1);
  for (const path of left.toSorted((a, b) => system(a) - system(b))) {
    const kept = path.startsWith(OLD);
    const place = placeOf(path.slice(kept ? OLD.length : NEW.length));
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
