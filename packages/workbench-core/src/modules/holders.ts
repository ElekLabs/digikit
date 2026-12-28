// Who holds a resource of the device, in words. The data is the section of `core` in each MODULES record (runtime `claim_words`): three words per claim, the
// service's name hash, the pool's, and `place << 16 | units` (the place plus one, 0 for a resource that is only counted). A runtime before it sends none, and then
// nothing is said. The one place of these texts, for the desktop app and the site.
import { poolHash, type DkModule } from '@digi/dk-session';
import { poolByHash } from '../gen_resources.ts';

const CORE_SECTION = poolHash('core').toString(16).padStart(8, '0');
const WORDS = 3;

export interface Claim {
  owner: number;
  pool: number;
  /** Which one of a resource with places, plus one; 0 for a count. */
  place: number;
  units: number;
}

/** What one loaded module holds of the services' pools. */
export interface Held {
  module: string;
  claims: readonly Claim[];
}

/** One module's share of one resource. */
export interface Holder {
  module: string;
  units: number;
  /** The places it holds, from 1, rising; empty for a count. */
  places: number[];
}

export function heldOf(modules: readonly Pick<DkModule, 'name' | 'sections'>[]): Held[] {
  return modules.map((m) => {
    const words = m.sections?.[CORE_SECTION] ?? [];
    const claims: Claim[] = [];
    for (let at = 0; at + WORDS <= words.length; at += WORDS) {
      const share = words[at + 2]!;
      claims.push({ owner: words[at]!, pool: words[at + 1]!, place: share >>> 16, units: share & 0xffff });
    }
    return { module: m.name, claims };
  });
}

/** The modules that hold the pool, the largest share first. */
export function holdersOf(held: readonly Held[], owner: number, pool: number): Holder[] {
  const holders = held.map((h) => {
    const mine = h.claims.filter((c) => c.owner === owner && c.pool === pool);
    return {
      module: h.module,
      units: mine.reduce((sum, c) => sum + c.units, 0),
      places: mine.flatMap((c) => (c.place ? [c.place] : [])).toSorted((a, b) => a - b),
    };
  });
  return holders.filter((h) => h.units > 0).toSorted((a, b) => b.units - a.units);
}

/** `place 2`, `places 1, 2`; empty for none. */
export function placesText(places: readonly number[]): string {
  return places.length ? `${places.length === 1 ? 'place' : 'places'} ${places.join(', ')}` : '';
}

function holderText(h: Holder, unit: string): string {
  const what = h.units === 1 ? unit.replace(/s$/, '') : unit;
  const where = placesText(h.places);
  return `${h.module} uses ${h.units} ${what}${where ? ` (${where})` : ''}`;
}

/** `lfo_shapes_1 uses 8 shapes, b uses 2 shapes`: every holder of the pool, the largest first; undefined when no loaded module is known to hold it. */
export function holdersText(held: readonly Held[], owner: number, pool: number): string | undefined {
  const unit = poolByHash(owner, pool)?.unit ?? 'units';
  const holders = holdersOf(held, owner, pool);
  return holders.length ? holders.map((h) => holderText(h, unit)).join(', ') : undefined;
}
