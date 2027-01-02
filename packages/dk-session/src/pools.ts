// The pools of a CAPACITY reply (v2): one entry per pool of the resource ledger and of the core, named by the name hashes of the owner (a service, or `core`) and of the
// pool. A host that wants a name for a hash reads the generated catalogue (workbench-core `gen_resources.ts`); this layer only decodes and finds by `<owner>.<name>`.

import { LIMIT_KIND, POOL_ENTRY_BYTES } from './gen_proto.ts';

/** One pool as the runtime reports it: `limit` and `used` in the unit of the pool (KiB for `core.store`, bytes for `core.arena` and `core.dsp_area`). */
export type PoolEntry = {
  owner: number;
  name: number;
  limit: number;
  used: number;
  /** The largest free piece, 0 where that has no meaning. */
  largest: number;
  /** Why the limit is what it is: a `LIMIT_KIND` number. */
  limitKind: number;
  /** On `core.dsp_cost`: what the device's system package adds to a machine's claim per voice (0: a package before it had terms). */
  voiceOffset?: number;
  /** On `core.dsp_cost`: the identity of the running firmware (INFO `fw_id`), null when the runtime does not say it. */
  fwId?: string | null;
};

/** The name hash of the runtime and the tools (FNV-1a, 32 bits): the same function as `dkheader::name_hash`. */
export function poolHash(s: string): number {
  let h = 0x811c9dc5;
  for (const c of new TextEncoder().encode(s)) h = Math.imul(h ^ c, 0x01000193) >>> 0;
  return h >>> 0;
}

/** The pool `<owner>.<name>` (`core.arena`, `machines.types`) of a reply, if the device reports it. */
export function poolOf(pools: readonly PoolEntry[], id: string): PoolEntry | undefined {
  const dot = id.indexOf('.');
  if (dot < 0) return undefined; // not `<owner>.<name>`: no pool is called so
  const [owner, name] = [poolHash(id.slice(0, dot)), poolHash(id.slice(dot + 1))];
  return pools.find((p) => p.owner === owner && p.name === name);
}

/** The letter and word of a limit kind, for "why this limit". */
export function limitKindName(kind: number): string {
  for (const [name, v] of Object.entries(LIMIT_KIND)) if (v === kind) return name.toLowerCase();
  return `kind ${kind}`;
}

const DSP_COST = [poolHash('core'), poolHash('dsp_cost')];

/** The entries of one CAPACITY reply body: `[total, start, entries]`. */
export function decodePoolPage(b: Uint8Array): { total: number; start: number; entries: PoolEntry[] } {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const [total, start, n] = [v.getUint16(0), v.getUint16(2), v.getUint16(4)];
  const entries: PoolEntry[] = [];
  for (let i = 0; i < n; i++) {
    const at = 6 + POOL_ENTRY_BYTES * i;
    if (at + POOL_ENTRY_BYTES > b.length) break;
    const [owner, name] = [v.getUint32(at), v.getUint32(at + 4)];
    entries.push({
      owner,
      name,
      limit: v.getUint32(at + 8),
      used: v.getUint32(at + 12),
      largest: v.getUint32(at + 16),
      limitKind: b[at + 20]!,
      ...(owner === DSP_COST[0] && name === DSP_COST[1] ? { voiceOffset: (v.getInt32(at + 20) << 8) >> 8 } : {}),
    });
  }
  return { total, start, entries };
}

/** The pool `<owner>.<name>` of a reply; throws when the device does not report it (a test that needs it says so). */
export function needPool(pools: readonly PoolEntry[], id: string): PoolEntry {
  const p = poolOf(pools, id);
  if (!p) throw new Error(`the device does not report the pool ${id}`);
  return p;
}
