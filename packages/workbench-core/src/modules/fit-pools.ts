// The pools of a device as the fit rule takes them (docs/plans/extensibility.md sections 4 and 6): the live CAPACITY entries (limit, used, largest, by owner and name
// hash) with the words and the shape the generated catalogue gives each pool: what a person calls it, and for a pool whose largest claim counts for every voice the
// `scale` and the pool it draws from. The rule itself is Rust (`pk_fit`); this only builds its request. No state: the catalogue is passed or the generated one is used.
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { POOLS, poolByHash, type PoolInfo } from '../gen_resources.ts';

/** One pool of a `pk_fit` request (packages/patchkit-apply/src/fit.rs). */
export type FitPool = {
  owner: number;
  name: number;
  limit: number;
  used: number;
  largest: number;
  /** The factor of a pool that counts its largest claim for every unit (the DSP voices); absent: a sum. */
  scale?: number;
  parentOwner?: number;
  parentName?: number;
  title?: string;
  label?: string;
  /** A resource that its loaded service does not offer (`notOfferedPools`). */
  notOffered?: boolean;
};

/**
 * The request pools for `entries`. `voices` is the device's DSP voices (`profile:dsp_voices`, which no CAPACITY entry carries): without it the scale of a pool
 * that counts its largest claim for every voice is read back from the entry itself (its used units are `largest * scale`), and a pool with nothing loaded stays a sum.
 */
export function fitPools(
  entries: readonly PoolEntry[],
  voices?: number,
  catalogue: readonly PoolInfo[] = POOLS,
): FitPool[] {
  const find = (owner: number, name: number) =>
    catalogue === POOLS ? poolByHash(owner, name) : catalogue.find((p) => p.ownerHash === owner && p.hash === name);
  return entries.map((e) => {
    const out: FitPool = {
      owner: e.owner,
      name: e.name,
      limit: e.limit,
      used: e.used,
      largest: e.largest,
    };
    const info = find(e.owner, e.name);
    if (!info) return out;
    if (info.title) out.title = info.title;
    if (info.label) out.label = info.label.trim();
    if (info.aggregate === 'max') {
      const scale = /^\d+$/.test(info.scale ?? '')
        ? Number(info.scale)
        : (voices ?? (e.largest > 0 ? e.used / e.largest : 0));
      if (scale > 0) out.scale = scale;
    }
    const parent = info.drawsFrom ? catalogue.find((p) => p.id === info.drawsFrom) : undefined;
    if (parent) {
      out.parentOwner = parent.ownerHash;
      out.parentName = parent.hash;
    }
    return out;
  });
}

/**
 * The request pools for the claims on a resource that a loaded service does not offer: the loader refuses such a claim, so the rule says no, as the device's fit does.
 * A service is loaded when `entries` has a pool of it; the pool of one that is not is not judged (the service may come with the module), nor is an unknown core name.
 */
export function notOfferedPools(
  claims: readonly { owner: number; pool: number }[],
  entries: readonly PoolEntry[],
): FitPool[] {
  const core = poolHash('core');
  const out = new Map<string, FitPool>();
  for (const { owner, pool } of claims) {
    if (owner === core || !entries.some((e) => e.owner === owner)) continue;
    if (entries.some((e) => e.owner === owner && e.name === pool)) continue;
    const title = poolTitle(owner, pool);
    const row: FitPool = { owner, name: pool, limit: 0, used: 0, largest: 0, notOffered: true };
    out.set(`${owner}.${pool}`, title ? { ...row, title } : row);
  }
  return [...out.values()];
}

/** One claim of a module as a row of the Workbench's needs list: what the pool is called, how many units and of what. */
export type NeedRow = { pool: string; units: number; unit: string; limitKind: string | null };

/**
 * The claims of a module (`pk_needs` `claims`: owner and pool name hashes) as rows, named from the catalogue; a pool it does not know shows its hashes in hex and has no unit.
 */
export function needRows(
  claims: readonly { owner: number; pool: number; units: number }[],
  catalogue: readonly PoolInfo[] = POOLS,
): NeedRow[] {
  return claims.map((c) => {
    const info = catalogue.find((p) => p.ownerHash === c.owner && p.hash === c.pool);
    const hex = (n: number) => `0x${n.toString(16).padStart(8, '0')}`;
    return {
      pool: info ? (info.title ?? info.label?.trim() ?? info.id) : `${hex(c.owner)}.${hex(c.pool)}`,
      units: c.units,
      unit: info?.unit ?? '',
      limitKind: info?.limitKind ?? null,
    };
  });
}

/** What a person calls the pool with these hashes (its title, else its menu label, else its id), or undefined for a pool the catalogue does not have. */
export function poolTitle(owner: number, name: number): string | undefined {
  const info = poolByHash(owner, name);
  return info ? (info.title ?? info.label?.trim() ?? info.id) : undefined;
}
