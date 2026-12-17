import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { parse as parseToml } from 'smol-toml';
import { cloneFile } from '../clone.ts';
import { repoRoot, type Device } from '../firmware-inputs.ts';
import { writeIdFile } from '../card/card-cache.ts';
import { cardStore, deviceProfile, expansionRegion, kitAreas, uploadStore } from '../emulator/device-data.ts';
import type { RuntimePlan } from '../rig/runtime-plan.ts';

/** Write-watch and card-overlay safety of the runtime proofs. */

// A `card.overlay` file holds, per sector written by the guest: u64 le sector, 64-byte mask (bit i of byte i / 8 names
// data byte i), 512 data bytes.
const SECTOR = 512;
const RECORD = 8 + 64 + SECTOR;
// Sectors of one settings copy (tools/device/dkproto SETTINGS_SECTORS).
const SETTINGS_SECTORS = 16;
export type SafetyPolicy = 'default' | 'fx-kit' | 'fx-routes';

export function* overlayRecords(blob: Buffer) {
  if (blob.length % RECORD) throw new Error(`overlay size ${blob.length} is not a multiple of ${RECORD}`);
  for (let at = 0; at < blob.length; at += RECORD)
    yield {
      sector: Number(blob.readBigUInt64LE(at)),
      mask: blob.subarray(at + 8, at + 72),
      data: blob.subarray(at + 72, at + RECORD),
    };
}

const overlaySectors = (file: string) => Array.from(overlayRecords(fs.readFileSync(file)), (r) => r.sector);

/** Sectors that lie in the module store of the device, sorted. */
function cardStoreHits(sectors: number[], device: Device): number[] {
  const { first, end } = cardStore(device);
  return sectors.filter((s) => first <= s && s < end).toSorted((a, b) => a - b);
}

/** Written module store sectors of an overlay, including the settings and selection copies. */
export function overlayWrites(overlay: string, device: Device): { store_sectors: number[] } {
  return { store_sectors: [...new Set(cardStoreHits(overlaySectors(overlay), device))] };
}

type Masked = { mask: Buffer; data: Buffer };

/** Overlay records for the sectors, sorted: the Rust parser wants strictly rising sectors. */
function pack(sectors: Map<number, Masked>): Buffer {
  const out = Buffer.alloc(sectors.size * RECORD);
  [...sectors]
    .toSorted((a, b) => a[0] - b[0])
    .forEach(([sector, { mask, data }], i) => {
      out.writeBigUInt64LE(BigInt(sector), i * RECORD);
      mask.copy(out, i * RECORD + 8);
      data.copy(out, i * RECORD + 72);
    });
  return out;
}

/** An overlay of whole sectors (sector number -> 512 bytes). */
export const encodeOverlay = (sectors: Map<number, Buffer>): Buffer =>
  pack(new Map([...sectors].map(([sector, data]) => [sector, { mask: Buffer.alloc(64, 0xff), data }])));

type Records = Map<number, { mask: Buffer; data: Buffer }>;
const parsed = new Map<string, { key: string; records: Records }>();

/** The records of an overlay file by sector. They are kept until the file changes: a reader asks for many sectors. */
function overlayOf(file: string): Records {
  if (!fs.existsSync(file)) return new Map();
  const st = fs.statSync(file);
  const key = `${st.size}:${st.mtimeMs}`;
  let hit = parsed.get(file);
  if (hit?.key !== key) {
    hit = { key, records: new Map(Array.from(overlayRecords(fs.readFileSync(file)), (r) => [r.sector, r])) };
    parsed.set(file, hit);
  }
  return hit.records;
}

const blobs = new WeakMap<Buffer, Records>();

/** The records of an overlay blob by sector, parsed once for each blob: a reader asks for one sector at a time (`slotImage` asks for thousands). */
function blobRecords(blob: Buffer): Records {
  let records = blobs.get(blob);
  if (!records) {
    records = new Map(Array.from(overlayRecords(blob), (r) => [r.sector, r]));
    blobs.set(blob, records);
  }
  return records;
}

/** The sectors FIRST on of the card the guest sees: BUF holds the image bytes, the `overlay.bin` next to it and then the optional EXTRA overlay blob go over them. */
export function layOver(buf: Buffer, first: number, card: string, extra?: Buffer): void {
  const records = [overlayOf(overlayFile(card)), extra ? blobRecords(extra) : new Map()];
  for (let n = 0; n * SECTOR < buf.length; n++)
    for (const map of records) {
      const r = map.get(first + n);
      if (r) for (let i = 0; i < SECTOR; i++) if (r.mask[i >> 3]! & (1 << (i & 7))) buf[n * SECTOR + i] = r.data[i]!;
    }
}

/**
 * The writes of a session: the records of an exported overlay minus those that only repeat OWN, the `overlay.bin` the card was loaded with
 * (the daemon exports its whole overlay). A guest write of the very bytes the card already held is not told apart from them.
 */
export function withoutOwn(exported: Buffer, own: Buffer): Buffer {
  const mine = new Map(Array.from(overlayRecords(own), (r) => [r.sector, r]));
  const repeats = (r: { sector: number; mask: Buffer; data: Buffer }) => {
    const m = mine.get(r.sector);
    if (!m) return false;
    for (let i = 0; i < SECTOR; i++)
      if (r.mask[i >> 3]! & (1 << (i & 7)) && (!(m.mask[i >> 3]! & (1 << (i & 7))) || m.data[i] !== r.data[i]))
        return false;
    return true;
  };
  return Buffer.concat(
    Array.from(overlayRecords(exported))
      .filter((r) => !repeats(r))
      .map((r) => pack(new Map([[r.sector, r]]))),
  );
}

/** One overlay of several, in order: later bytes win. */
export function mergeOverlays(...blobs: Buffer[]): Buffer {
  const all = new Map<number, Masked>();
  for (const blob of blobs)
    for (const r of overlayRecords(blob)) {
      const cur = all.get(r.sector) ?? { mask: Buffer.alloc(64), data: Buffer.alloc(SECTOR) };
      for (let i = 0; i < SECTOR; i++)
        if (r.mask[i >> 3]! & (1 << (i & 7))) {
          cur.data[i] = r.data[i]!;
          cur.mask[i >> 3]! |= 1 << (i & 7);
        }
      all.set(r.sector, cur);
    }
  return pack(all);
}

/** The `overlay.bin` that sits next to a card image: the daemon applies it on load. */
export const overlayFile = (card: string): string => path.join(path.dirname(card), 'overlay.bin');

export const cardOverlay = (card: string): Buffer =>
  fs.existsSync(overlayFile(card)) ? fs.readFileSync(overlayFile(card)) : Buffer.alloc(0);

/**
 * A card is a directory with `card.img` and its own `overlay.bin`. `link` makes one that shares the base image (a hard link: no copy;
 * `cloneFile` only where linking fails, e.g. across volumes) and holds `overlay` as its writes. Returns the new `card.img`.
 */
export function linkCard(base: string, dir: string, overlay: Buffer): string {
  const card = path.join(dir, 'card.img');
  fs.mkdirSync(dir, { recursive: true });
  fs.rmSync(card, { force: true });
  try {
    fs.linkSync(base, card);
  } catch {
    cloneFile(base, card);
  }
  fs.writeFileSync(overlayFile(card), overlay);
  // The content id of the new card (`card.key`, which the daemon puts in its snapshot key): the id of the base and the sha256 of the
  // writes, so equal content in another directory finds the snapshot and other writes never share one. A base with no id gives none.
  const id = path.join(dir, 'card.key');
  const baseId = path.join(path.dirname(base), 'card.key');
  fs.rmSync(id, { force: true });
  if (fs.existsSync(baseId)) {
    const text = createHash('sha256')
      .update(`${fs.readFileSync(baseId, 'utf8').trim()}\0${createHash('sha256').update(overlay).digest('hex')}`)
      .digest('hex')
      .slice(0, 32);
    writeIdFile(id, text);
  }
  return card;
}

/** The card as the guest left it: a new card in DIR with the writes of BASE, then those of the session's exported OVERLAY file. */
export function cardAfter(base: string, overlayFile: string, dir: string): string {
  return linkCard(base, dir, mergeOverlays(cardOverlay(base), fs.readFileSync(overlayFile)));
}

const hex = (n: number) => `0x${n.toString(16)}`;

/** The first symbol `<owner>@...:<name>` of the plan, if any. */
function ownedSymbol(plan: RuntimePlan, owner: string, name: string): number | undefined {
  for (const [key, value] of Object.entries(plan.symbols))
    if (key.startsWith(`${owner}@`) && key.slice(key.indexOf(':') + 1) === name) return value;
  return undefined;
}

/**
 * Bytes of each of the three boot-built machine tables (A, B and C) that core/rows relocates on a device with run-time machine types: a row of 10 longs for
 * every type up to the end of the platform table `machine_types` (`dynamic_first` of `runtime/platform/rows/types.toml` plus the device's `machine_type_rows`).
 * It is the `RAM_TABLE_BYTES` of `runtime/platform/rows/src/cf/<device>/machine-ram.s`; `machineTableHoles` checks the plan against it.
 */
export function machineTableBytes(device: Device): number {
  const types = parseToml(fs.readFileSync(path.join(repoRoot(), 'runtime/platform/rows/types.toml'), 'utf8')) as Record<
    string,
    { dynamic_first?: number }
  >;
  const rows = deviceProfile(device).limits.machine_type_rows;
  const first = types[device]?.dynamic_first;
  if (rows === undefined || first === undefined) throw new Error(`${device}: no machine_type_rows or dynamic_first`);
  return (first + rows) * 10 * 4;
}

/** The three machine tables of core/rows, as `[start, size]`. */
const MACHINE_TABLES = ['mf_ram_a', 'mf_ram_b', 'mf_ram_c'] as const;

/**
 * The extents of the machine tables of core/rows in `plan`, each `tableBytes` long. None where the plan has no `mf_ram_*` symbol (core/rows relocates
 * the tables only where its `ref_ram_*` sites are declared for the device); a plan with some of them, or two that lie closer than `tableBytes`, is a
 * disagreement between the plan and the source and throws rather than exempting a wrong range.
 */
export function machineTableHoles(plan: RuntimePlan, tableBytes: number): [number, number][] {
  const starts = MACHINE_TABLES.map((name) => ({ name, at: ownedSymbol(plan, 'core/rows', name) }));
  const present = starts.filter((t): t is { name: (typeof MACHINE_TABLES)[number]; at: number } => t.at !== undefined);
  if (present.length === 0) return [];
  if (present.length !== MACHINE_TABLES.length)
    throw new Error(`core/rows has only ${present.map((t) => t.name)} of ${MACHINE_TABLES.join(', ')} in the plan`);
  const sorted = [...present].toSorted((a, b) => a.at - b.at);
  for (let i = 1; i < sorted.length; i++)
    if (sorted[i]!.at - sorted[i - 1]!.at < tableBytes)
      throw new Error(
        `${sorted[i - 1]!.name} to ${sorted[i]!.name} is ${sorted[i]!.at - sorted[i - 1]!.at} bytes, under a table of ${tableBytes}`,
      );
  return present.map((t) => [t.at, tableBytes]);
}

/** Where the firmware or the hardware writes inside module statics (`[start, size]`, sorted): card reads land by DMA in the buffers of core/runtime (an image of an older runtime lacks some), and the firmware fills the machine tables that core/rows relocated. */
export function dmaHoles(plan: RuntimePlan): [number, number][] {
  const holes: [number, number][] = [];
  const hole = (name: string, size: number) => {
    const start = ownedSymbol(plan, 'core/runtime', name);
    if (start !== undefined) holes.push([start, size]);
    return start !== undefined;
  };
  const stageBytes = deviceProfile(plan.base.device as Device).limits.stage_bytes;
  if (stageBytes === undefined) throw new Error(`no limits.stage_bytes in the ${plan.base.device} profile`);
  if (!hole('DKRT_STAGE', stageBytes)) throw new Error('no symbol core/runtime:DKRT_STAGE');
  hole('DKRT_SECBUF', 512);
  hole('DKRT_UPLOAD_BUF', 36896);
  hole('DKRT_SDK_BUF', 17408); // the SDK file calls' table streams (card reads land by DMA)
  hole('DKRT_IO_TASK', 16496); // the I/O task's stack, TCB and semaphore (the kernel writes them)
  hole('DKRT_AUX_TASK', 4208); // the helper task's stack, TCB and semaphores (the kernel writes them)
  hole('DKRT_STORE_PEEK', 512);
  hole('DKRT_STORE_FP', 512);
  // The store listing's catalog reads (`storage_adapter.rs`: the Files calls of a service that lists the store) land by DMA in two private statics. They are
  // not exported, so the plan names them by their mangled path.
  const listing = (leaf: string, size: number) => {
    const key = Object.keys(plan.symbols).find(
      (k) => k.startsWith('core/runtime@') && new RegExp(`storage_adapter\\d+${leaf}$`).test(k),
    );
    const at = key === undefined ? undefined : plan.symbols[key];
    if (at !== undefined) holes.push([at, size]);
  };
  listing('FP', 512);
  listing('SCRATCH', 4096);
  const pdw = ownedSymbol(plan, 'core/plusdrive-write', 'DKPW_DMA'); // the +Drive adapter's buffers that the firmware's file code writes
  if (pdw !== undefined) holes.push([pdw, 640]);
  // The machine tables of core/rows (`machineTableHoles`). Why the watch needs holes here and no later arming: the firmware's boot code fills them
  // AFTER the watch arms. Measured on the sequencer boot of the one device that has them (writewatch summary: one CACR write; 1727 stores logged from
  // instruction 44.06M to 44.09M, all after it): the fill loops at PCs 0x400a5f6c, 0x400a5f8a and 0x400a6016 and a clear loop at 0x40115b74, all stock
  // firmware, stores to mf_ram_a, _b and _c. Arming later would also hide the stores of a module that runs in that window, so the tables are exempted
  // by their exact range instead. Only a device whose port declares the `ref_ram_*` sites has them (core/rows module.toml, `devices` of those ops; the
  // source `machine-ram.s` exists for that device alone): on the others the firmware's tables stay in its own bss, outside `cf.expansion`, so the watch
  // never sees them. Within the runtime rig, this is the first target of that device I found that boots core/rows under this watch (the other
  // targets of the device apply their own image and arm nothing), so no earlier run could have shown it.
  if (ownedSymbol(plan, 'core/rows', MACHINE_TABLES[0]) !== undefined)
    holes.push(...machineTableHoles(plan, machineTableBytes(plan.base.device as Device)));
  // The header sector of the settings record is a hole only together with the record.
  if (hole('DKRT_SETTINGS', SETTINGS_SECTORS * SECTOR)) hole('DKRT_SETTINGS_HDR', 512);
  return holes.toSorted((a, b) => a[0] - b[0] || a[1] - b[1]);
}

/** Write-watch log cap of the runtime proof: a heap device's package code runs from the claimed block, so one boot logs about 149k stores that runtimeSafety discounts afterwards. */
const WATCH_LOG_LIMIT = 500_000;

/** The write-watch environment of the runtime proof: the module RAM minus the DMA holes of core/runtime, and the PCs of the modules that may write. */
export function runtimeWatchEnv(planFile: string, out: string): Record<string, string> {
  const plan: RuntimePlan & { regions: Record<string, number[]> } = JSON.parse(fs.readFileSync(planFile, 'utf8'));
  const [lo, hi] = expansionRegion(plan.base.device as Device, plan.base.version);
  const ranges: string[] = [];
  let at = lo;
  for (const [start, size] of dmaHoles(plan)) {
    if (start > at) ranges.push(`${hex(at)}-${hex(start)}`); // adjacent holes leave no range between them
    at = start + size;
  }
  ranges.push(`${hex(at)}-${hex(hi)}`);
  return {
    DIGI_WRITE_WATCH: ranges.join(','),
    DIGI_WRITE_WATCH_AFTER: 'cacr',
    DIGI_WRITE_WATCH_ALLOW_PC: `${hex(lo)}-${hex(lo + plan.regions['cf.expansion']![0]!)}`,
    DIGI_FLUSH_CHECK: '1',
    DIGI_WRITE_WATCH_OUT: out,
    // One numbered log and summary per emulator, as runtimeSafety expects.
    DIGI_WRITE_WATCH_SEQ: '1',
    DIGI_WRITE_WATCH_LIMIT: String(WATCH_LOG_LIMIT),
  };
}

/**
 * The settings copies (both) are written by the services of the card that keep settings: the fx routes (policy `fx-routes`) and
 * the machines service (sticky type map, key `machines.types`, flushed on the first boot that loads a machine on a fresh card).
 */
function runtimePolicy(device: Device, name: SafetyPolicy, cardServices: readonly string[]) {
  if (name !== 'default' && name !== 'fx-kit' && name !== 'fx-routes')
    throw new Error(`unknown runtime safety policy: ${String(name)}`);
  const store = cardStore(device);
  return {
    name,
    firmware_areas: name === 'default' ? [] : kitAreas(device),
    store_extra: name === 'fx-routes' || cardServices.includes('machines') ? [store.setA, store.setB] : [],
  };
}

/** The card sectors an overlay may not contain: store sectors other than the selection copies and the policy's extras, and low sectors other than those and the kit areas. */
function runtimeCardPolicy(sectors: number[], device: Device, areas: [number, number][], extra: number[]) {
  const { selA, selB, first, end, firmwareFirst } = uploadStore(device);
  const allowed = [selA, selB];
  const unique = [...new Set(sectors)];
  return {
    // Below the firmware's own project sectors and outside the module store range.
    outsideStore: unique.filter((s) => s < firmwareFirst && !(first <= s && s < end)).toSorted((a, b) => a - b),
    invalid_store: [...new Set(cardStoreHits(sectors, device))]
      .filter((s) => !allowed.includes(s) && !extra.includes(s))
      .toSorted((a, b) => a - b),
    invalid_low: unique
      .filter((s) => s < firmwareFirst && !allowed.includes(s) && !areas.some(([lo, hi]) => lo <= s && s < hi))
      .toSorted((a, b) => a - b),
  };
}

/** The log lines that are reported events: the watch counts each of them in the summary's `events`. */
const EVENT_LINES = new Set(['w', 'r', 'card', 'dma']);

/**
 * The stores of a watch log (the file of SUMMARY) whose writer lies outside CODE. The log must hold every event the summary counted (stores and
 * also DMA, loads and card commands, which have no `pc`); only the stores are checked for their writer.
 */
function strayStores(
  summary: string,
  data: Record<string, unknown>,
  code: readonly (readonly [number, number])[],
): number {
  const log = summary.replace(/\.summary\.json$/, '.jsonl');
  const lines = fs
    .readFileSync(log, 'utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line) as { t: string; pc: string })
    .filter((e) => EVENT_LINES.has(e.t));
  if (lines.length !== data.events) {
    const cause =
      data.logged === WATCH_LOG_LIMIT
        ? `the log reached DIGI_WRITE_WATCH_LIMIT (${WATCH_LOG_LIMIT}): raise WATCH_LOG_LIMIT`
        : 'the log is incomplete or inconsistent with the summary';
    throw new Error(`${log}: ${lines.length} logged events of ${String(data.events)} counted: ${cause}`);
  }
  return lines.filter((e) => e.t === 'w' && !code.some(([lo, hi]) => lo <= Number(e.pc) && Number(e.pc) < hi)).length;
}

/** After the owned processes exit: every sequenced watch log needs a complete clean summary, and every overlay a clean card policy. */
export function runtimeSafety(
  device: Device,
  output: string,
  overlays: string[],
  minEmulators: number,
  policy: SafetyPolicy,
  storeExtra: readonly number[],
  /** Names of the service files on the card (`neededServices`): a settings writer widens the policy. */
  cardServices: readonly string[],
  /**
   * Spans [lo, hi) of the runtime's own code that the run's boots placed after the watch was armed (a heap device's arena and package block, two separate blocks,
   * each with its guards, read from `DKRT_MEM` with `runtimeCode`): its stores are the runtime's, like those of the object the watch's `ALLOW_PC` names, so they are not strays. Empty on a device whose arena
   * lies in the object itself.
   */
  runtimeCode: readonly (readonly [number, number])[] = [],
) {
  if (minEmulators < 1 || !overlays.length)
    throw new Error('runtime safety needs observed emulators and exported overlays');
  const facts = runtimePolicy(device, policy, cardServices);
  facts.store_extra = [...new Set([...facts.store_extra, ...storeExtra])];
  const { dir, name: stem } = path.parse(output);
  const indexed = (suffix: string) => {
    const files = new Map<number, string>();
    for (const file of fs.readdirSync(dir)) {
      if (!file.startsWith(`${stem}-`) || !file.endsWith(`.${suffix}`)) continue;
      const index = file.slice(stem.length + 1, file.length - suffix.length - 1);
      if (!/^\d+$/.test(index)) throw new Error(`malformed watch sequence filename: ${path.join(dir, file)}`);
      files.set(Number(index), path.join(dir, file));
    }
    return files;
  };
  const logs = indexed('jsonl');
  const summaries = indexed('summary.json');
  if (
    logs.size < minEmulators ||
    [...logs.keys()].some((k) => k >= logs.size) ||
    logs.size !== summaries.size ||
    [...logs.keys()].some((k) => !summaries.has(k))
  )
    throw new Error(
      `missing or incomplete sequenced emulator summaries: ${logs.size} logs [${[...logs.keys()]}], ${summaries.size} summaries, ${minEmulators} emulators expected`,
    );
  let events = 0;
  let flush = 0;
  let cpushl = 0;
  for (const file of summaries.values()) {
    const data = JSON.parse(fs.readFileSync(file, 'utf8')) as Record<string, unknown>;
    for (const key of ['events', 'cpushl'] as const)
      if (!Number.isInteger(data[key]) || (data[key] as number) < 0) throw new Error(`invalid ${key} in ${file}`);
    if (!Array.isArray(data.flush_hits)) throw new Error(`invalid flush_hits in ${file}`);
    events += runtimeCode.length ? strayStores(file, data, runtimeCode) : (data.events as number);
    flush += data.flush_hits.length;
    cpushl += data.cpushl as number;
  }
  const cards = overlays.map((file) => {
    const sectors = overlaySectors(file);
    return {
      path: file,
      sectors: sectors.length,
      ...runtimeCardPolicy(sectors, device, facts.firmware_areas, facts.store_extra),
    };
  });
  return {
    policy: facts,
    emulators: summaries.size,
    write_events: events,
    flush_hits: flush,
    cpushl,
    overlays: cards,
    pass: events === 0 && flush === 0 && cards.every((c) => !c.invalid_store.length && !c.invalid_low.length),
  };
}
