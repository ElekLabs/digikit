// The pure logic of the Memory panel (no DOM, no Tauri): the pools a device reports, one bar each, split into one segment per loaded module.
// Host tests: apps/desktop/ui/tests/memory/memory.test.ts.
//
// The data is CAPACITY (every pool: limit, used, largest, limit kind), MODULES (which modules are loaded) and, per module, what its file takes (`needs_of` of
// packages/dkheader, through patchkit.wasm: packages/workbench-core/src/modules/dkneeds.ts): the memory and the claims on pools, from the matching file of the local
// library. What `used` holds beyond the known modules (the runtime's own, a module that is not in the library) is one "other" segment. Nothing that is only ticked or
// pending is shown: the bars are what the device holds now. Pools are named from the generated catalogue (workbench-core `gen_resources.ts`).

import { ARENA_HDR } from '@digi/dk-session/gen_proto';
import { HEALTH_FLAG } from '@digi/dk-session/gen_host_dir';
import type { PoolEntry } from '@digi/dk-session';
import { POOLS, type PoolInfo } from '@digi/workbench-core/gen_resources.ts';
import type { Needs } from '@digi/workbench-core/modules/fit.ts';
import { holdersOf, placesText, type Held, type Holder } from '@digi/workbench-core/modules/holders.ts';

// ARENA_HDR (the arena's block header): the `largest` of `core.arena` is a payload, while `free` adds up block sizes. `core.dsp_area`'s `largest` is a raw gap.

/** The type of a module, which sets its colour: the library's groups. A module that is not in the library is `other`. */
export type SegmentKind = 'machine' | 'effect' | 'tool' | 'other';

/** What the panel knows of a library module: its header name (the name MODULES reports), a label, its group and its needs. */
export interface KnownModule {
  name: string;
  label: string;
  group: 'Machines' | 'Effects' | 'Filters' | 'LFO shapes' | 'Tools' | 'Services' | null;
  needs: Needs | null;
}

export interface Segment {
  /** The module's name, or `other`. */
  id: string;
  label: string;
  kind: SegmentKind;
  amount: number;
  /** The places it holds of a resource with places, from 1; absent for a count. */
  places?: number[];
}

export interface Bar {
  /** The pool: `<owner>.<name>` of the catalogue, or its two hashes in hex for a pool it does not have. */
  resource: string;
  /** The name the user sees: the catalogue's title, else the menu label, else the id. */
  label: string;
  /** What the bar counts and why its limit is what it is, as a hover text. */
  hint: string;
  /** Why the limit is what it is: `format`, `physical`, `budget` or `slots` (the catalogue; the device reports the same number). */
  limitKind: string;
  /** Bytes (shown in KiB) or a count. */
  bytes: boolean;
  limit: number;
  /** What the device says is used. It can be above `limit`: then `over` is set and the segments add up to `used`. */
  used: number;
  /** One per loaded module that takes some of the pool, then `other` for the rest of `used`. */
  segments: Segment[];
  free: number;
  /** The largest single free block (never above `free`). The fit check needs one block, not the total. */
  largest: number;
  /** Free memory is split: the largest block is smaller than the free total allows (see `ARENA_HDR`). */
  split: boolean;
  /** `used` is above `limit`. */
  over: boolean;
}

/** Why a limit is what it is, in the words of the hover text of a bar. */
const WHY: Record<string, string> = {
  format: 'a number saved in projects and kits, so it stays',
  physical: "the device's DSP voices and time",
  budget: 'memory this device reserves for it',
  slots: 'a count the firmware has; the runtime goes around it',
  internal: "a table of the runtime's own: memory runs out first, so this is rarely the limit you meet",
};

/** A pool that reports no limit (the cost pools draw from another pool) has this limit. */
const NO_LIMIT = 0xffffffff;

/** What a loaded module takes of the pool `info`: its memory for the two memory pools, one for the module count, its claims for any other. */
function take(n: Needs, info: PoolInfo): number {
  if (info.id === 'core.dsp_area') return n.DSP_AREA ?? 0;
  if (info.id === 'core.arena') return n.ARENA ?? 0;
  if (info.id === 'core.modules') return 1;
  return (n.claims ?? [])
    .filter((c) => c.owner === info.ownerHash && c.pool === info.hash)
    .reduce((a, c) => a + c.units, 0);
}

const KINDS: Record<NonNullable<KnownModule['group']>, SegmentKind> = {
  Machines: 'machine',
  Effects: 'effect',
  Filters: 'tool',
  'LFO shapes': 'tool',
  Tools: 'tool',
  Services: 'tool',
};

/** Only byte pools name a largest block; a count (rows, slots, modules) has `largest` 0 by contract (abi.toml) and is never split. */
const isSplit = (bytes: boolean, largest: number, header: number, free: number): boolean =>
  bytes && largest + header < free;

/**
 * The bars for a device, in the order of the reply: a bar for every pool the device reports that has a menu label in the catalogue (the DIGIKIT menu's MEMORY page shows the
 * same pools) and a limit (the Digitakt II has no page rows; the firmware heap has a bar only on a device whose runtime memory comes from it, and no module takes a part
 * of it, so its bar is `used` as one "other" part). The selection paths, the staging buffer and the store say nothing a user can act on. `pools` is CAPACITY, `loaded` the names
 * MODULES reports (in its order), `library` the local library's modules.
 */
export function buildBars(
  pools: readonly PoolEntry[],
  loaded: string[],
  library: KnownModule[],
  catalogue: readonly PoolInfo[] = POOLS,
  /** What the device says each loaded module holds (`heldOf`); it goes before the library's needs. */
  held: readonly Held[] = [],
): Bar[] {
  const bars: Bar[] = [];
  for (const c of pools) {
    const info = catalogue.find((p) => p.ownerHash === c.owner && p.hash === c.name);
    if (!info?.label || c.limit === 0 || c.limit === NO_LIMIT) continue;
    const bytes = info.unit === 'bytes';
    const used = c.used;
    const free = Math.max(0, c.limit - used);
    const segments: Segment[] = [];
    let known = 0;
    const holders = new Map<string, Holder>(holdersOf(held, c.owner, c.name).map((h) => [h.module, h]));
    for (const name of loaded) {
      const m = library.find((x) => x.name === name);
      const holder = holders.get(name);
      const amount = Math.min(holder?.units ?? (m?.needs ? take(m.needs, info) : 0), used - known);
      if (amount <= 0) continue;
      segments.push({
        id: name,
        label: m?.label ?? name,
        kind: m?.group ? KINDS[m.group] : 'other',
        amount,
        ...(holder?.places.length ? { places: holder.places } : {}),
      });
      known += amount;
    }
    if (used > known) segments.push({ id: 'other', label: 'Other', kind: 'other', amount: used - known });
    const why = WHY[info.limitKind ?? ''];
    bars.push({
      resource: info.id,
      label: info.title ?? info.label.trim(),
      hint: `Why this limit: ${why ?? 'not classified'} (${info.limitKind ?? 'unknown'}).`,
      limitKind: info.limitKind ?? 'unknown',
      bytes,
      limit: c.limit,
      used,
      segments,
      free,
      largest: Math.max(0, Math.min(c.largest, free)),
      split: isSplit(bytes, c.largest, info.id === 'core.arena' ? ARENA_HDR : 0, free),
      over: used > c.limit,
    });
  }
  return bars;
}

/**
 * What to tell the user about the device's memory from the health flags of its newest HEALTH log entry (`DkrtHealth.flags`; null when the ring has none), or null when
 * all is well. The bits are `HEALTH_FLAG` (abi.toml).
 */
export function memoryWarning(healthFlags: number | null): string | null {
  if (healthFlags === null) return null;
  const lines: string[] = [];
  if (healthFlags & HEALTH_FLAG.MEMORY_DAMAGED)
    lines.push("The runtime's memory is damaged: no module is loaded, reloaded or unloaded until the device restarts.");
  if (healthFlags & HEALTH_FLAG.HEAP_BAD)
    lines.push('The firmware heap looks corrupt (its free lists are damaged), so its figures are not reliable.');
  return lines.length ? lines.join(' ') : null;
}

/** `259 KiB`: one decimal below 10 KiB, whole KiB above. */
export function kibText(bytes: number): string {
  const k = bytes / 1024;
  return `${k < 10 ? Math.round(k * 10) / 10 : Math.round(k)} KiB`;
}

/** An amount of a bar: KiB for bytes, the number for rows and slots. */
export const amountText = (bar: Pick<Bar, 'bytes'>, n: number): string => (bar.bytes ? kibText(n) : String(n));

/** At the end of a bar: `259 KiB / 512 KiB`, or `2 / 8` for a count. */
export const usedText = (bar: Bar): string => `${amountText(bar, bar.used)} / ${amountText(bar, bar.limit)}`;

/** The hover text of a segment: the module's name and its amount. */
export const segmentTitle = (bar: Bar, s: Segment): string =>
  s.kind === 'other'
    ? `Other: ${amountText(bar, s.amount)} (not from a module of your library)`
    : `${s.label}: ${amountText(bar, s.amount)}`;

/** One line of the per-module table under a bar: the module, its type and what it takes of the resource. */
export interface ModuleRow {
  id: string;
  label: string;
  kind: SegmentKind;
  /** `259 KiB`, or `1` for a count. */
  text: string;
}

/**
 * The per-module rows of a bar, largest first, `Other` last: the same segments the bar draws, with their amounts in words. They come from the
 * device's pools (CAPACITY) and the needs of each loaded module's file (`buildBars`); no other data source.
 */
export function moduleRows(bar: Bar): ModuleRow[] {
  const rows = bar.segments.map((s) => ({
    id: s.id,
    label: s.label,
    kind: s.kind,
    text: s.places ? `${amountText(bar, s.amount)} (${placesText(s.places)})` : amountText(bar, s.amount),
    amount: s.amount,
  }));
  const named = rows
    .filter((r) => r.kind !== 'other')
    .toSorted((a, b) => b.amount - a.amount || a.id.localeCompare(b.id));
  return [...named, ...rows.filter((r) => r.kind === 'other')].map(({ amount: _amount, ...r }) => r);
}

/** The free text: the total, and the largest block when memory is split so that it is smaller than the total. */
export const freeText = (bar: Bar): string =>
  bar.bytes && bar.split
    ? `Free: ${amountText(bar, bar.free)}, largest block ${amountText(bar, bar.largest)}`
    : `Free: ${amountText(bar, bar.free)}`;

/** The hover text of the free part. */
export const freeTitle = freeText;

/** The line under a bar, if it has something to say: over the limit, or free memory split into smaller blocks. */
export const noteText = (bar: Bar): string | null =>
  bar.over
    ? `Over the limit by ${amountText(bar, bar.used - bar.limit)}`
    : bar.bytes && bar.split
      ? freeText(bar)
      : null;

/** The width of a part of a bar in percent of its limit, or of `used` when that is above the limit (the segments stay proportional). */
export const widthPct = (bar: Bar, n: number): number => {
  const span = Math.max(bar.limit, bar.used);
  return span ? (100 * n) / span : 0;
};

/** A count bar is drawn as one cell per slot when it has at most this many (Machines 8, Parameters 16): slots, not a length. */
export const MAX_CELLS = 32;

/** One cell of a count bar: the kind of the module that holds the slot (`free` when none), its hover text, and whether it is past the limit. */
export interface SlotCell {
  kind: SegmentKind | 'free';
  title: string;
  over: boolean;
}

/** The cells of a count bar, in the order of its segments then the free slots; null for a byte bar or one with too many slots. */
export function slotCells(bar: Bar): SlotCell[] | null {
  const span = Math.max(bar.limit, bar.used);
  if (bar.bytes || span === 0 || span > MAX_CELLS) return null;
  const cells: SlotCell[] = [];
  for (const s of bar.segments)
    for (let i = 0; i < s.amount; i++)
      cells.push({ kind: s.kind, title: segmentTitle(bar, s), over: cells.length >= bar.limit });
  while (cells.length < bar.limit) cells.push({ kind: 'free', title: freeTitle(bar), over: false });
  return cells;
}
