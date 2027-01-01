// The match of the module files of a card to the library modules. The header says what a module is; its folder is only storage.
import { ROLE_PORT } from '../modules/header-reader.ts';
import { onCardFile, type CardFile } from './contents.ts';

/** What is known of a card file's header: its module id, not read yet, or not readable. */
export type CardHeader = { id: string } | 'unread' | 'unreadable';

export interface MatchFile {
  path: string;
  header: CardHeader;
}

/** What a card file says of the module it is. A port file is none. */
export const cardHeader = (file: CardFile): CardHeader =>
  onCardFile<CardHeader>(file, {
    whole: (f) => (f.header.role === ROLE_PORT ? 'unreadable' : { id: f.header.name }),
    // a damaged file is still the module its header names
    damaged: (f) => (f.header && f.header.role !== ROLE_PORT ? { id: f.header.name } : 'unreadable'),
    foreign: () => 'unreadable',
    unread: () => 'unread',
  });

/** `secondCopy`: another card file is the module. `unknown`: no header id, so nothing is claimed. */
export type CardMatch<M> =
  { kind: 'module' | 'secondCopy'; module: M } | { kind: 'notInLibrary' } | { kind: 'unknown' };

/**
 * The match of each card file, by its path. Of several files with one id, the file at the module's `path` is the module, else the first one;
 * the others are second copies. A module with no `path` (unknown type) has no right path.
 */
export function matchCard<M extends { id: string; path?: string }>(
  files: readonly MatchFile[],
  library: readonly M[],
): Map<string, CardMatch<M>> {
  const byId = new Map(library.map((m) => [m.id, m]));
  const idOf = (f: MatchFile): string => (typeof f.header === 'string' ? '' : f.header.id);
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
