// What the way back makes of a move that digikit made since the update (card/placement.ts): the old file of the module goes where the module is
// now, which is where the selection names it. Pure. A move counts only when its file is at the new path and not at the old one.
import type { Moved } from '../card/kept-update.ts';
import { createCardMoves, type Card } from './card-moves.ts';
import { oldPath, type Begun } from './update-state.ts';

/** Where the file of `path` is now, over one move or more. Undefined: it did not move. */
function movedTo(moves: readonly Moved[], card: Card, path: string): string | undefined {
  let at = path;
  const passed = new Set<string>();
  while (!card.has(at) && !passed.has(at)) {
    passed.add(at);
    at = moves.findLast((m) => m.from === at)?.to ?? at;
  }
  return at !== path && card.has(at) ? at : undefined;
}

/**
 * The record and the card as if each moved file had been at its new path from the start. `renames` moves the kept old files to match; they are
 * all that the card needs, because the record is followed again each time it is read. Safe to do again.
 */
export function followMoves(begun: Begun, card: Card) {
  const files = { ...begun.files };
  const left = begun.left && { ...begun.left };
  const renames = createCardMoves(card);
  const moved: { from: string; to: string }[] = [];
  for (const { from } of begun.moves ?? []) {
    const to = movedTo(begun.moves!, card, from);
    if (to === undefined) continue;
    const kept = oldPath(begun, from);
    if (renames.at(kept) !== undefined) {
      // an old file is kept for the new path already: this one stays as one whose place is empty
      if (renames.at(oldPath(begun, to)) !== undefined) continue;
      renames.rename(kept, oldPath(begun, to));
    }
    const entry = files[from];
    if (entry) {
      const ours = [...new Set([...(files[to]?.ours ?? []), ...entry.ours])];
      files[to] = { ...files[to], ...entry, ours };
      delete files[from];
    }
    if (left?.[from] !== undefined) {
      left[to] = left[from];
      delete left[from];
    }
    // over two moves the place between is no news
    if (!moved.some((m) => m.to === to)) moved.push({ from, to });
  }
  const followed: Begun = { ...begun, files, ...(left && { left }) };
  return { begun: followed, card: renames.card(), renames: renames.list(), moved };
}
