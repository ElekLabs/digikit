/**
 * The rows of SETTINGS > DIGIKIT > MEMORY for a CAPACITY reply (`mem_row`, `fill_mem` of menu.c): one row for each pool, in the order of the reply, that has a menu label
 * (the `label` of its `[[core_pool]]` or `[[service.resource]]`, from the generated catalogue `sdk/gen/catalogue.json`) and a limit. A row is the label padded to 4, a space,
 * an 8-character bar (`|` used, `.` free), a space, a percent for `core.arena`, `core.dsp_area`, `core.heap` and `core.dsp_cost` and used/limit for any other pool,
 * a space and a letter that says why the limit is what it is: F format, P physical, B budget, S slots.
 */
import fs from 'node:fs';
import path from 'node:path';
import { repoRoot } from '@digi/test-support';
import type { PoolEntry } from '@digi/dk-session';

type Catalogue = {
  core: { id: string; owner_hash: string; hash: string; label: string | null }[];
  services: { hash: string; pools: { id: string; hash: string; label: string | null }[] }[];
};

/** The menu label of each pool of the catalogue by `owner.name` hashes in hex, and the pool ids the page shows as a percent. */
function labels(): { label: Map<string, string>; id: Map<string, string> } {
  const doc = JSON.parse(fs.readFileSync(path.join(repoRoot(), 'sdk/gen/catalogue.json'), 'utf8')) as Catalogue;
  const label = new Map<string, string>();
  const id = new Map<string, string>();
  const note = (owner: string, hash: string, poolId: string, text: string | null) => {
    const key = `${Number(owner)}.${Number(hash)}`;
    id.set(key, poolId);
    if (text) label.set(key, text);
  };
  for (const c of doc.core) note(c.owner_hash, c.hash, c.id, c.label);
  for (const s of doc.services) for (const p of s.pools) note(s.hash, p.hash, p.id, p.label);
  return { label, id };
}

const PERCENT = new Set(['core.arena', 'core.dsp_area', 'core.heap', 'core.dsp_cost']);
/** The letters of `LIMIT_KIND`: format, physical, budget, slots (`limit_letter` of menu.c). */
const LETTER = ['F', 'P', 'B', 'S'];

export function memoryRows(pools: readonly PoolEntry[]): string[] {
  const { label, id } = labels();
  const rows: string[] = [];
  for (const p of pools) {
    const key = `${p.owner}.${p.name}`;
    const text = label.get(key);
    if (!text || p.limit === 0) continue; // a pool with no label or no limit has no row
    const used = Math.min(p.used, p.limit);
    const full = Math.floor((used * 8) / p.limit);
    const bar = '|'.repeat(full) + '.'.repeat(8 - full);
    const tail = PERCENT.has(id.get(key)!) ? `${Math.floor((used * 100) / p.limit)}%` : `${p.used}/${p.limit}`;
    rows.push(`${text.padEnd(4)} ${bar} ${tail} ${LETTER[p.limitKind] ?? 'B'}`);
  }
  return rows;
}
