// What an update has left on the card, and the next moves that follow from it. Pure: the card and the running package in, a state or a list of
// renames out. update-record.ts reads the card and does the moves; package-update.ts and package-restore.ts give the order.
import { SYSTEM_PACKAGE_PATH } from '../runtime/system-package.ts';

/** The record of an update that has begun. It is on the card from before the first change until the new package runs. */
export interface Begun {
  /** The content hash (as LIST gives it) of the old system package: the one that is known to run. */
  from: string;
  /** The content hash of the new one. */
  to: string;
  /** The card files that the update replaces. */
  files: string[];
}

export const RECORD_PATH = 'digikit/update';
/** The new system package, until it takes the live path. */
export const STAGED_PACKAGE = 'digikit/update-new/system.dksp';
/** Where the old file of `path` is kept. */
export const oldPath = (path: string): string => `digikit/update-old/${relative(path)}`;
/** Where a file of the update goes when the old one comes back. */
export const asidePath = (path: string): string => `digikit/update-new/${relative(path)}`;
const relative = (path: string): string => (path === SYSTEM_PACKAGE_PATH ? 'system.dksp' : path);

/** The files of the card by path, with their content hash. */
export type Card = ReadonlyMap<string, string>;

/** What the device runs: undefined `hash` for a package that does not say, `support` false for a core without a package. */
export interface Running {
  support: boolean;
  hash?: string;
}

/**
 * - `none`: no update has begun;
 * - `complete`: the new package runs, only the old files and the record are left to remove;
 * - `stale`: the card has another package now, not from this update;
 * - `pending`: not complete. It goes on, or the way back is taken.
 */
export type UpdateState = 'none' | 'complete' | 'stale' | 'pending';

export function updateState(begun: Begun | undefined, card: Card, running: Running): UpdateState {
  if (!begun) return 'none';
  if (running.hash === begun.to) return 'complete';
  const live = card.get(SYSTEM_PACKAGE_PATH);
  if (live === undefined || live === begun.from || live === begun.to) return 'pending';
  // another package on the live path: an update with a new target replaces it, and keeps the old one while it does
  return running.hash === live || !card.has(oldPath(SYSTEM_PACKAGE_PATH)) ? 'stale' : 'pending';
}

/** Whether the old system package is there to come back. */
export const hasWayBack = (begun: Begun, card: Card): boolean =>
  card.get(SYSTEM_PACKAGE_PATH) === begun.from || card.has(oldPath(SYSTEM_PACKAGE_PATH));

/** One change of the card. A rename needs a free target, so a `delete` comes first where one is there. */
export type Move = { delete: string } | { rename: string; to: string };

const take = (card: Card, from: string, to: string): Move[] => [
  ...(card.has(to) ? [{ delete: to }] : []),
  { rename: from, to },
];

/** Before the card files are planned again: a file that was kept and not yet replaced goes back, so the plan sees it. */
export const unkeepMoves = (begun: Begun, card: Card): Move[] =>
  begun.files.filter((p) => !card.has(p) && card.has(oldPath(p))).map((p) => ({ rename: oldPath(p), to: p }));

/** Keep the old files of `paths`. An old file that is kept already stays: what is at its path now is from an attempt of this update. */
export const keepMoves = (paths: readonly string[], card: Card): Move[] =>
  paths.filter((p) => card.has(p) && !card.has(oldPath(p))).map((p) => ({ rename: p, to: oldPath(p) }));

/** The staged package to the live path. The old one (`from`) is kept; without a record there is nothing to keep. */
export function swapMoves(begun: Begun | undefined, card: Card): Move[] {
  const live = card.get(SYSTEM_PACKAGE_PATH);
  const old = oldPath(SYSTEM_PACKAGE_PATH);
  const out: Move[] = [];
  if (live !== undefined)
    out.push(
      begun && live === begun.from && !card.has(old)
        ? { rename: SYSTEM_PACKAGE_PATH, to: old }
        : { delete: SYSTEM_PACKAGE_PATH },
    );
  out.push({ rename: STAGED_PACKAGE, to: SYSTEM_PACKAGE_PATH });
  return out;
}

/** The moves of the way back for one path: the file of the update aside, the old one to its place. Nothing when no old one is kept. */
function backMoves(path: string, card: Card): Move[] {
  const old = oldPath(path);
  if (!card.has(old)) return [];
  return [...(card.has(path) ? take(card, path, asidePath(path)) : []), { rename: old, to: path }];
}

/** The way back: the system package first, because it starts the device; then each card file on its own, so one failure stops no other. */
export function wayBackMoves(begun: Begun, card: Card): { package: Move[]; files: { path: string; moves: Move[] }[] } {
  return {
    package: card.get(SYSTEM_PACKAGE_PATH) === begun.from ? [] : backMoves(SYSTEM_PACKAGE_PATH, card),
    files: begun.files.map((path) => ({ path, moves: backMoves(path, card) })).filter((f) => f.moves.length > 0),
  };
}

/** What is left of an update, removed; the record last. */
export function cleanupMoves(card: Card): Move[] {
  const left = [...card.keys()].filter((p) => p.startsWith('digikit/update-'));
  return [...left, ...(card.has(RECORD_PATH) ? [RECORD_PATH] : [])].map((p) => ({ delete: p }));
}
