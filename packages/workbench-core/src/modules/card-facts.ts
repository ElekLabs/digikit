// The needs and provided services of the .dkm, .dks and .dkport files on the card, read from their headers.
import { DkError, DkSession } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { readFw, readNeeds, readProvides, type Need } from './services.ts';
import type { DkEntry } from '@digi/dk-session';
import type { LibraryModule } from './transfer-types.ts';
import { PORT_EXT, isProvider, headerWithKeys } from './card-store.ts';

/**
 * The needs of each `.dkm` and `.dks` on the card and the service each `.dks` provides, read from the header and header table of the files (READ).
 * A library module with the same size and hash is read from the library. `known` holds header buffers already read.
 */
export async function cardFacts(
  s: DkSession,
  reader: HeaderReader,
  card: DkEntry[],
  library: LibraryModule[],
  known: Record<string, Uint8Array | null> = {},
): Promise<CardFacts> {
  const headers = { ...known };
  const mine = new Map(library.map((m) => [m.path, m]));
  for (const c of card) {
    if (!hasFacts(c.path) || headers[c.path] !== undefined || libraryBytes(mine, c)) continue;
    headers[c.path] = await headerWithKeys(s, c.path).catch((e) => {
      if (e instanceof DkError && e.kind === 'device') return null;
      throw e;
    });
  }
  return factsOf(reader, card, library, headers);
}

export interface CardFacts {
  needs: { path: string; needs: Need[] }[];
  provides: Record<string, number>;
  portFw: Record<string, string>;
  unread: number;
}

const hasFacts = (path: string): boolean => isProvider(path) || path.endsWith('.dkm');

/** The bytes of the library file that is the card file (same size and hash). */
const libraryBytes = (mine: Map<string, LibraryModule>, c: DkEntry): Uint8Array | undefined => {
  const m = mine.get(c.path);
  return m && m.file_size === c.size && m.hash === c.hash ? m.bytes : undefined;
};

/** The same facts from header buffers already read; a file with none counts as `unread`. */
export function factsOf(
  reader: HeaderReader,
  card: DkEntry[],
  library: LibraryModule[],
  headers: Record<string, Uint8Array | null>,
): CardFacts {
  const mine = new Map(library.map((m) => [m.path, m]));
  const needs: { path: string; needs: Need[] }[] = [];
  const provides: Record<string, number> = {};
  const portFw: Record<string, string> = {};
  let unread = 0;
  for (const c of card) {
    const isService = isProvider(c.path);
    if (!hasFacts(c.path)) continue;
    const bytes = libraryBytes(mine, c) ?? headers[c.path];
    if (!bytes) {
      unread++;
      continue;
    }
    needs.push({ path: c.path, needs: readNeeds(reader, bytes) });
    const p = isService ? readProvides(reader, bytes) : null;
    if (p) provides[c.path] = p.hash32;
    if (c.path.endsWith(PORT_EXT)) {
      const fw = readFw(reader, bytes);
      if (fw) portFw[c.path] = fw;
    }
  }
  return { needs, provides, portFw, unread };
}
