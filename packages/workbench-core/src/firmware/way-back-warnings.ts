// What the user reads before the way back changes anything: what happened since the update that going back would undo or damage. Pure: the record,
// the card's listing and what runs go in, sentences come out (docs/design/update-without-flash.md, "What happened in between").
import { MODULES_FOLDER } from '../modules/card-store.ts';
import { deletedModules, oldPath, type Begun, type Running } from './update-state.ts';

/** An older digikit takes a project file above this size as no file and writes over it (docs/design/digikit-project.md). */
const OLD_PROJECT_BYTES = 16 * 1024;
/** The project files; the folders below it hold archive copies, which are never written over. */
const PROJECT = /^projects\/[^/]+\.dkp$/;

export function wayBackWarnings(
  begun: Begun,
  entries: readonly { path: string; size: number; hash: string }[],
  running: Running,
): string[] {
  const card = new Map(entries.map((e) => [e.path, e.hash]));
  const lines: string[] = [];
  if (begun.core && running.core && begun.core !== running.core)
    lines.push(
      'The device was flashed after this update. The old system package may not start. If so, install the system package again.',
    );
  const large = entries.filter((e) => PROJECT.test(e.path) && e.size > OLD_PROJECT_BYTES).map((e) => e.path);
  if (large.length)
    lines.push(
      `Project files larger than 16 KB: ${large.join(', ')}. An older digikit can write over them when you save the project.`,
    );
  const changed = Object.entries(begun.files)
    .filter(([path, entry]) => {
      const there = card.get(path);
      const old = card.get(oldPath(begun, path));
      // `placed`: what stood there when the card step ended, also when an earlier run that stopped had written it. Without it the card step never
      // ended, and nothing is known about who wrote the file.
      const updates = !entry.placed || there === entry.placed || entry.ours.includes(there ?? '');
      return path.startsWith(MODULES_FOLDER) && old && there && there !== old && !updates;
    })
    .map(([path]) => path);
  if (changed.length)
    lines.push(
      `Changed after the update: ${changed.join(', ')}. The old file goes back. The file there now moves to digikit/saved/.`,
    );
  const deleted = deletedModules(begun, card);
  if (deleted.length) lines.push(`Deleted after the update, and not put back: ${deleted.join(', ')}.`);
  return lines;
}
