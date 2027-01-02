// What the user reads before the way back changes anything: what happened since the update that putting it back would undo or damage. Pure: the record,
// the card's listing and what runs go in, sentences come out (docs/design/update-without-flash.md, "What happened in between").
import { isFolderEntry } from '@digi/dk-session';
import { MODULES_FOLDER } from '../card/paths.ts';
import { followMoves } from './followed-moves.ts';
import { cardFiles, isKept, oldPath, type Begun, type Running } from './update-state.ts';

/** An older digikit takes a project file above this size as no file and writes over it (docs/design/digikit-project.md). */
const OLD_PROJECT_BYTES = 16 * 1024;
/** The project files; the folders below it hold archive copies, which are never written over. */
const PROJECT = /^projects\/[^/]+\.dkp$/;

/** One line for the modules, services and port files of one case; none when there are none. */
const line = (paths: string[], words: (named: string) => string): string[] =>
  paths.length ? [words(paths.toSorted().join(', '))] : [];

/**
 * What was added, replaced or deleted since the card step, by the user or by anyone else. Without `left` the card step never ended, and nothing is
 * known about who wrote what.
 */
function changes(held: Begun, listed: ReadonlyMap<string, string>): string[] {
  // a module that digikit moved is compared at its new path, with its old file there
  const { begun, card, moved } = followMoves(held, listed);
  if (!begun.left) return [];
  const moves = moved.map(({ from, to }) => ({ text: `${from} to ${to}`, old: card.has(oldPath(begun, to)) }));
  const left = new Map(Object.entries(begun.left));
  const now = cardFiles(card);
  const hasOld = (path: string) => card.has(oldPath(begun, path));
  const differ = [...now].filter(([path, hash]) => left.get(path) !== hash).map(([path]) => path);
  const gone = [...left.keys()].filter((path) => !now.has(path));
  const stays = (path: string) => isKept(begun) && path.startsWith(MODULES_FOLDER);
  return [
    ...line(
      moves.filter((m) => m.old).map((m) => m.text),
      (f) => `Moved since the update: ${f}. The old file is put back at the new path.`,
    ),
    ...line(
      moves.filter((m) => !m.old).map((m) => m.text),
      (f) => `Moved since the update: ${f}.`,
    ),
    ...line(
      differ.filter(hasOld),
      (f) => `Replaced since the update: ${f}. The old file is put back. The file there now moves to digikit/saved/.`,
    ),
    ...line(
      differ.filter((p) => !hasOld(p)),
      (f) => `Added or replaced since the update: ${f}. It stays, and it may not load on the old version.`,
    ),
    ...line(
      gone.filter((p) => hasOld(p) && stays(p)),
      (f) => `No longer at its place since the update: ${f}. It is not put back.`,
    ),
    ...line(
      gone.filter((p) => hasOld(p) && !stays(p)),
      (f) => `No longer at its place since the update: ${f}. The old file is put back.`,
    ),
    ...line(
      gone.filter((p) => !hasOld(p)),
      (f) => `No longer at its place since the update: ${f}.`,
    ),
  ];
}

export function wayBackWarnings(
  begun: Begun,
  entries: readonly { path: string; size: number; hash: string }[],
  running: Running,
): string[] {
  const flashed = begun.core && running.core && begun.core !== running.core;
  // an empty folder has an entry of its own, which is no file
  const files = entries.filter((e) => !isFolderEntry(e));
  const large = files.filter((e) => PROJECT.test(e.path) && e.size > OLD_PROJECT_BYTES).map((e) => e.path);
  return [
    ...(flashed
      ? [
          'The device was flashed after this update. The old system package may not start. If so, install the system package again.',
        ]
      : []),
    ...line(
      large,
      (f) => `Project files larger than 16 KB: ${f}. An older digikit can write over them when you save the project.`,
    ),
    ...changes(begun, new Map(files.map((e) => [e.path, e.hash]))),
  ];
}

/** Whether the user has read every warning there is now. */
export const allRead = (warnings: readonly string[], read: readonly string[]): boolean =>
  warnings.every((w) => read.includes(w));
