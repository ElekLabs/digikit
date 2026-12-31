// The needs and provided services of the .dkm, .dks and .dkport files on the card, read from their headers.
import { DkError, DkSession } from '@digi/dk-session';
import { type HeaderReader } from './header-reader.ts';
import { readFw, readNeeds, readProvides, type Need } from './services.ts';
import type { DkEntry } from '@digi/dk-session';
import type { LibraryModule } from './transfer-types.ts';
import { PORT_EXT, isProvider } from '../card/paths.ts';
import { headerWithKeys } from '../card/read.ts';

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
  const mine = byStorePath(library);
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
  /** The files whose needs are unknown: no header read, or a `.dkm` or `.dks` whose header table cannot be read. While there is one, nothing is deleted as unused. */
  unknown: string[];
}

const hasFacts = (path: string): boolean => isProvider(path) || path.endsWith('.dkm');

const byStorePath = (library: LibraryModule[]): Map<string, LibraryModule> =>
  new Map(library.flatMap((m) => (m.group === null ? [] : [[m.path, m] as const])));

/** The bytes of the library file that is the card file (same size and hash). */
const libraryBytes = (mine: Map<string, LibraryModule>, c: DkEntry): Uint8Array | undefined => {
  const m = mine.get(c.path);
  return m && m.file_size === c.size && m.hash === c.hash ? m.bytes : undefined;
};

/** The same facts from header buffers already read; a file with none is `unknown`. */
export function factsOf(
  reader: HeaderReader,
  card: DkEntry[],
  library: LibraryModule[],
  headers: Record<string, Uint8Array | null>,
): CardFacts {
  const mine = byStorePath(library);
  const needs: { path: string; needs: Need[] }[] = [];
  const provides: Record<string, number> = {};
  const portFw: Record<string, string> = {};
  const unknown: string[] = [];
  for (const c of card) {
    const isService = isProvider(c.path);
    if (!hasFacts(c.path)) continue;
    const bytes = libraryBytes(mine, c) ?? headers[c.path];
    // a port file needs nothing; a module or service file says what it needs in its header table
    if (!bytes || (!c.path.endsWith(PORT_EXT) && !reader.header(bytes)?.table)) unknown.push(c.path);
    needs.push({ path: c.path, needs: bytes ? readNeeds(reader, bytes) : [] });
    if (!bytes) continue;
    const p = isService ? readProvides(reader, bytes) : null;
    if (p) provides[c.path] = p.hash32;
    if (c.path.endsWith(PORT_EXT)) {
      const fw = readFw(reader, bytes);
      if (fw) portFw[c.path] = fw;
    }
  }
  return { needs, provides, portFw, unknown };
}
