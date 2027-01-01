// The renames and deletes that change a card, planned on a copy of its listing, so that each one sees the ones before it. Pure.

/** The files of the card by path, with their content hash. */
export type Card = ReadonlyMap<string, string>;

/** One change of the card. A rename needs a free target. */
export type Move = { delete: string } | { rename: string; to: string };

/** The folder of the files that an update must not delete and cannot leave where they are. Nothing loads or lists them. */
const SAVED = 'digikit/saved';

export const isSaved = (path: string): boolean => path.startsWith(SAVED);

export function createCardMoves(card: Card) {
  const now = new Map(card);
  const moves: Move[] = [];
  const rename = (from: string, to: string) => {
    now.set(to, now.get(from)!);
    now.delete(from);
    moves.push({ rename: from, to });
  };
  return {
    /** The hash at `path`, after the moves so far. */
    at: (path: string): string | undefined => now.get(path),
    rename,
    delete(path: string): void {
      now.delete(path);
      moves.push({ delete: path });
    },
    /** Move the file at `path` to a free name in the saved folder, which ends in `name`. */
    save(path: string, name: string): void {
      let n = 1;
      const to = () => `${SAVED}${n > 1 ? `-${n}` : ''}/${name}`;
      while (now.has(to())) n++;
      rename(path, to());
    },
    list: (): readonly Move[] => moves,
    /** The card after the moves so far. */
    card: (): Card => now,
  };
}
