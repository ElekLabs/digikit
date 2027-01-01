// What a file of the card is, by what was read of it: the one meaning for everyone who reads the card. A busy reply is no state of a file: the
// read throws.
import type { DkEntry } from '@digi/dk-session';
import { isWholeFile, type DecodedHeader, type HeaderReader } from '../modules/header-reader.ts';

/** What was read of a module, service or port file: its header and keys table. `failed`: the card does not give all of them. */
export interface CardRead {
  head: Uint8Array;
  failed?: true;
}

export type CardFile = DkEntry &
  (
    | { state: 'whole'; header: DecodedHeader; head: Uint8Array }
    /** Cut short, on a bad sector or empty. `header`: null when what could be read does not decode. */
    | { state: 'damaged'; header: DecodedHeader | null; head: Uint8Array }
    /** It reads well and it is not our format. */
    | { state: 'foreign'; head: Uint8Array }
    | { state: 'unread' }
  );

/** What a file is. No `read`: it is not read. */
export function cardFile(reader: HeaderReader, entry: DkEntry, read: CardRead | undefined): CardFile {
  if (!read) return { ...entry, state: 'unread' };
  const { head, failed } = read;
  const header = head.length ? reader.header(head) : null;
  if (failed || !entry.size || (header && !isWholeFile(header, entry.size)))
    return { ...entry, state: 'damaged', header, head };
  return header ? { ...entry, state: 'whole', header, head } : { ...entry, state: 'foreign', head };
}

/** Every state has its answer: a new state does not compile until each consumer says what it does with it. */
export const onCardFile = <T>(
  file: CardFile,
  to: { [S in CardFile['state']]: (file: Extract<CardFile, { state: S }>) => T },
): T => (to[file.state] as (file: CardFile) => T)(file);

/** The bytes of a file that is all there: what a row or a match may say of it. */
export const wholeHead = (file: CardFile): Uint8Array | undefined =>
  onCardFile(file, {
    whole: (f) => f.head,
    damaged: () => undefined,
    foreign: (f) => f.head,
    unread: () => undefined,
  });

/** The bytes its header table is read from: also a cut file whose header decodes, so that nothing it needs is taken for unused. */
export const tableHead = (file: CardFile): Uint8Array | undefined =>
  onCardFile(file, {
    whole: (f) => f.head,
    damaged: (f) => (f.header ? f.head : undefined),
    foreign: (f) => f.head,
    unread: () => undefined,
  });
