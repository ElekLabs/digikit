// The match of the module files of a card to the library modules. The header says what a module is; its folder is only storage.
import type { HeaderReader } from '../modules/header-reader.ts';
import { headerInfo } from '../modules/library-module.ts';

/** What is known of a card file's header: its module id, not read yet, or not readable. */
export type CardHeader = { id: string } | 'unread' | 'unreadable';

export interface CardFile {
  path: string;
  header: CardHeader;
}

/** The header of a card file from its bytes: absent while not read, null when the read failed. */
export function cardHeader(reader: HeaderReader, bytes: Uint8Array | null | undefined): CardHeader {
  if (bytes === undefined) return 'unread';
  const h = bytes && headerInfo(reader, bytes);
  return h ? { id: h.name } : 'unreadable';
}

/** `secondCopy`: another card file is the module. `unknown`: no header id, so nothing is claimed. */
export type CardMatch<M> =
  { kind: 'module' | 'secondCopy'; module: M } | { kind: 'notInLibrary' } | { kind: 'unknown' };

/**
 * The match of each card file, by its path. Of several files with one id, the file at the module's `path` is the module, else the first one;
 * the others are second copies. A module with no `path` (unknown type) has no right path.
 */
export function matchCard<M extends { id: string; path?: string }>(
  files: readonly CardFile[],
  library: readonly M[],
): Map<string, CardMatch<M>> {
  const byId = new Map(library.map((m) => [m.id, m]));
  const idOf = (f: CardFile): string => (typeof f.header === 'string' ? '' : f.header.id);
  const chosen = new Map<string, string>(); // module id: the card path that is the module
  for (const f of files) {
    const m = byId.get(idOf(f));
    if (m && (f.path === m.path || !chosen.has(m.id))) chosen.set(m.id, f.path);
  }
  return new Map(
    files.map((f): [string, CardMatch<M>] => {
      const id = idOf(f);
      if (!id) return [f.path, { kind: 'unknown' }];
      const module = byId.get(id);
      if (!module) return [f.path, { kind: 'notInLibrary' }];
      return [f.path, { kind: chosen.get(id) === f.path ? 'module' : 'secondCopy', module }];
    }),
  );
}
