// Resolution of a raw coverage window: the load table of each generation (the recorder's memory snapshot decoded by `patchkit addr`), the names of the
// hit addresses, and the functions of each module. The recorder resolves nothing, so a change here never changes the key of a device test.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { readAddrMap } from '../addrmap-file.ts';
import { isFunction, type MapEntry } from './map-entry.ts';
import { decodeAddresses, RUNTIME_MODULE, type RawFile, type RawWindow } from './raw.ts';

/** One test's window, resolved. */
export interface CoverageCase {
  device: string;
  /** The test file (the stem of the raw file's name). */
  file: string;
  test: string;
  /** Function names that ran, per module. */
  hit: Map<string, string[]>;
  /** The addresses of the instructions that ran, per module: offsets from its load address, absolute for the runtime (`runtime-<8 hex digits of the image sha256>`). */
  insns: Map<string, number[]>;
  /** The window started from a cold boot (a snapshot miss): a restored start skips the boot and init of the runtime, so its functions would show as never hit. */
  cold: boolean;
  /** `Session.loadResult.start_used` of the window (`cold`, `snapshot`, `snapshot-cache`, ...): boot and init are recorded only when it is `cold`. */
  startUsed: string;
  /** Replaced runtimes of the window whose hits had no load table (counted as unresolved): functions only they ran show as never hit. */
  lostGenerations: number;
  /** Hits no map names, and the hits of lost generations. */
  unresolved: number;
}

export interface Tools {
  patchkit: string;
  /** The repository root (`patchkit --root`). */
  root: string;
  /** The module map `pack --addrmap` wrote for a device (`dist/modules/<device>/<leaf>.addrmap.json`). */
  moduleMap: (device: string, module: string) => string;
}

interface Load {
  id: string;
  base: number;
  size: number;
  dsp_base?: number;
}

interface Resolved {
  addr: number;
  name: string | null;
  layer: string | null;
  sym_addr: number | null;
}

/** `patchkit addr` takes the addresses as arguments: stay far below the limit of the command line. */
const CHUNK = 4000;

function addr(tools: Tools, args: string[]): string {
  const r = spawnSync(tools.patchkit, ['--root', tools.root, 'addr', ...args], {
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  if (r.status !== 0) throw new Error(`patchkit addr ${args.slice(0, 4).join(' ')}: ${r.stderr || r.error}`);
  return r.stdout;
}

/** What the recorder had to read: patchkit's own list for the ship map and this snapshot (`--format expected`: a core-only boot has no system package, so its statics are not in the list). A snapshot that lacks one of them would decode a wrong table, so it is an error. */
function checkSnapshot(tools: Tools, shipMap: string, snapshot: Record<string, string>): void {
  const flags = Object.entries(snapshot).flatMap(([symbol, hex]) => ['--snapshot', `${symbol}=${hex}`]);
  const reads = JSON.parse(addr(tools, ['--map', shipMap, ...flags, '--format', 'expected'])) as {
    symbol: string;
    len: number;
  }[];
  for (const r of reads)
    if ((snapshot[r.symbol]?.length ?? -1) !== r.len * 2)
      throw new Error(
        `coverage: the snapshot lacks ${r.symbol} (${r.len} bytes) that ${shipMap} lists: the recorder's read plan is out of date`,
      );
}

export function loadTable(tools: Tools, shipMap: string, snapshot: Record<string, string>): Load[] {
  checkSnapshot(tools, shipMap, snapshot);
  const flags = Object.entries(snapshot).flatMap(([symbol, hex]) => ['--snapshot', `${symbol}=${hex}`]);
  const table = JSON.parse(addr(tools, ['--map', shipMap, ...flags, '--format', 'loads'])) as { modules: Load[] };
  return table.modules;
}

function resolveAddresses(tools: Tools, maps: string[], loads: Load[], addrs: number[]): Resolved[] {
  const out: Resolved[] = [];
  for (let i = 0; i < addrs.length; i += CHUNK) {
    const stdout = addr(tools, [
      ...maps.flatMap((m) => ['--map', m]),
      ...loads.flatMap((l) => [
        '--load',
        `${l.id}=${l.base.toString(16)}`,
        ...(l.dsp_base === undefined ? [] : ['--dsp-base', `${l.id}=${l.dsp_base.toString(16)}`]),
      ]),
      ...addrs.slice(i, i + CHUNK).map((a) => `cf:0x${a.toString(16)}`),
    ]);
    out.push(...(JSON.parse(stdout).results as Resolved[]));
  }
  return out;
}

const readEntries = (file: string): MapEntry[] => readAddrMap<{ entries: MapEntry[] }>(file).entries;

/** The ColdFire functions of each module of a device: the runtime from the ship map, a module from its map. */
export function functionsOf(shipMap: string, moduleMaps: Map<string, string>): Map<string, string[]> {
  const found = new Map<string, string[]>();
  const names = (file: string) =>
    [
      ...new Set(
        readEntries(file)
          .filter(isFunction)
          .map((e) => e.name),
      ),
    ].toSorted();
  found.set(RUNTIME_MODULE, names(shipMap));
  for (const [id, file] of moduleMaps) if (fs.existsSync(file)) found.set(id, names(file));
  return found;
}

/** The modules a case loaded, with the map of each that has one (an id with no pack, such as `port`, has none: its hits stay unresolved). */
export interface Resolution {
  c: CoverageCase;
  /** The module ids of every load table of the case, with the map file of each that has one. */
  moduleMaps: Map<string, string>;
}

/**
 * Resolve one raw case. Each window is resolved against the load table of its own generation; a replaced runtime with no table (it lived and died inside
 * one window) is lost: its hits are counted, never resolved against another generation's table. `shipMap` is the copy beside the raw file.
 */
export function resolveCase({ file, raw }: RawFile, tools: Tools): Resolution {
  const shipMap = path.join(path.dirname(file), raw.image.ship_map);
  const imageKey = `${RUNTIME_MODULE}-${raw.image.syx_sha256.slice(0, 8)}`;
  const byFunction = new Map<string, { module: string; name: string }>();
  const offsets = new Map<string, Set<number>>();
  const moduleMaps = new Map<string, string>();
  let unresolved = 0;
  let lostGenerations = 0;
  const windows: [RawWindow, number[]][] = raw.windows.map((w) => [w, decodeAddresses(w.hits)]);
  for (const [w, hits] of windows) {
    if (!w.snapshots?.length) {
      lostGenerations++;
      unresolved += hits.length;
      continue;
    }
    // a module that is live in several reads (the same id) is placed by the latest read
    const byId = new Map<string, Load>();
    for (const snapshot of w.snapshots) for (const l of loadTable(tools, shipMap, snapshot)) byId.set(l.id, l);
    const loads = [...byId.values()];
    const mine = new Map<string, string>();
    for (const l of loads) {
      const file = tools.moduleMap(raw.device, l.id.split('/').at(-1)!);
      if (fs.existsSync(file)) mine.set(l.id, file);
    }
    for (const [id, file] of mine) moduleMaps.set(id, file);
    if (hits.length === 0) continue;
    for (const r of resolveAddresses(tools, [shipMap, ...mine.values()], loads, hits)) {
      if (!r.name || r.sym_addr === null || r.layer !== 'our') {
        unresolved++;
        continue;
      }
      const load = loads.find((l) => r.addr >= l.base && r.addr < l.base + l.size);
      const module = load?.id ?? RUNTIME_MODULE;
      const placedIn = load ? module : imageKey;
      (offsets.get(placedIn) ?? offsets.set(placedIn, new Set()).get(placedIn)!).add(r.addr - (load?.base ?? 0));
      byFunction.set(`${module}\0${r.name}`, { module, name: r.name });
    }
  }
  const hit = new Map<string, string[]>();
  for (const f of byFunction.values()) (hit.get(f.module) ?? hit.set(f.module, []).get(f.module)!).push(f.name);
  return {
    c: {
      device: raw.device,
      file: raw.file,
      test: raw.test,
      hit: new Map([...hit].map(([m, names]) => [m, names.toSorted()])),
      insns: new Map([...offsets].map(([m, set]) => [m, [...set].toSorted((a, b) => a - b)])),
      cold: raw.start_used === 'cold',
      startUsed: raw.start_used,
      lostGenerations,
      unresolved,
    },
    moduleMaps,
  };
}
