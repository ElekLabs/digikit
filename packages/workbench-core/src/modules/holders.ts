// Who holds a resource of the device, in words. The workbench works it out from what it has: the modules MODULES reports and the claims in each one's file (the header
// table of the card file, or the needs of the library's build). The device says nothing for it. A claim made while the device runs (a send place) is in no file, so
// the count the device gives for the pool says that there is more. The one place of these texts, for the desktop app and the site.
import { fmtVersion, type DkEntry, type PoolEntry } from '@digi/dk-session';
import { cardFile, tableHead, type CardRead } from '../card/contents.ts';
import { poolByHash } from '../gen_resources.ts';
import type { HeaderReader } from './header-reader.ts';
import type { LibraryModule } from './transfer-types.ts';

export interface Claim {
  owner: number;
  pool: number;
  units: number;
}

/** What one loaded module claims; null when the workbench does not have its file. */
export interface Held {
  module: string;
  claims: readonly Claim[] | null;
}

/**
 * What each loaded module claims. The card file of the module's name and version says it; without one, the library's build of that name and version does.
 * `versions` is what MODULES says is loaded: a file of another version is not the module.
 */
export function loadedClaims(
  reader: HeaderReader,
  loaded: readonly string[],
  versions: Readonly<Record<string, string>>,
  card: readonly DkEntry[],
  reads: Readonly<Record<string, CardRead>>,
  library: readonly LibraryModule[],
): Held[] {
  const onCard = card.flatMap((c) => {
    const bytes = c.path.endsWith('.dkm') ? tableHead(cardFile(reader, c, reads[c.path])) : undefined;
    const header = bytes ? reader.header(bytes) : null;
    return header?.table ? [header] : [];
  });
  return loaded.map((module) => {
    const version = versions[module];
    const isIt = (name: string, other: string): boolean =>
      name === module && (version === undefined || other === version);
    const file = onCard.find((h) => isIt(h.name, fmtVersion(h.version)));
    const claims = file
      ? file.table!.claims.map(([owner, pool, units]) => ({ owner, pool, units }))
      : library.find((m) => !m.uncompiled && isIt(m.name, m.version))?.needs?.claims;
    return { module, claims: claims ?? null };
  });
}

/**
 * `lfo_shapes_1 uses 8 shapes, b uses 2 shapes, 1 more in use`: who holds the pool, the largest share first, then what the device counts beyond them and the
 * modules whose file is not known. Undefined when there is nothing to say: a pool of the core (no module's file claims it), or nothing is known to hold it, or the
 * files claim more than the device counts (they are not what is loaded).
 */
export function holdersText(
  held: readonly Held[],
  owner: number,
  pool: number,
  capacity: readonly PoolEntry[] | null,
): string | undefined {
  const info = poolByHash(owner, pool);
  if (info?.id.startsWith('core.')) return undefined;
  const unit = info?.unit ?? 'units';
  const holders = held
    .map((h) => ({
      module: h.module,
      units: (h.claims ?? []).filter((c) => c.owner === owner && c.pool === pool).reduce((sum, c) => sum + c.units, 0),
    }))
    .filter((h) => h.units > 0)
    .toSorted((a, b) => b.units - a.units);
  const parts = holders.map((h) => `${h.module} uses ${h.units} ${h.units === 1 ? unit.replace(/s$/, '') : unit}`);
  // a pool that counts its largest claim for every voice is no sum of the claims
  const used =
    info?.aggregate === 'max' ? undefined : capacity?.find((e) => e.owner === owner && e.name === pool)?.used;
  const rest = used === undefined ? undefined : used - holders.reduce((sum, h) => sum + h.units, 0);
  if (rest !== undefined && rest < 0) return undefined;
  if (rest) parts.push(`${rest} ${holders.length ? 'more ' : ''}in use`);
  if (!parts.length) return undefined;
  // a module whose file is not known matters only while something of the pool is not accounted for
  const unknown = rest === 0 ? [] : held.filter((h) => !h.claims).map((h) => h.module);
  if (unknown.length) parts.push(`what ${unknown.join(' and ')} ${unknown.length === 1 ? 'uses' : 'use'} is not known`);
  return parts.join(', ');
}
