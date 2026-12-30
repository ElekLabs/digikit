import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { expect } from 'vitest';
import { HOST_DIR_BYTES, HOST_DIR_SYMBOL, HOST_ID, HostDirectoryError, hostAddress } from '@digi/dk-session';
import { repoRoot, word, type Device } from '@digi/test-support';
import { type Session } from '@digi/test-support/device';

/** Where a recorder writes: `DIGI_COVERAGE_OUT` from the repository root (the Nx task's declared output), else `out/coverage`. */
const outDir = () => path.resolve(repoRoot(), process.env.DIGI_COVERAGE_OUT ?? 'out/coverage');

/** `schema` of a raw file; the reader is tools/devtools/coverage/raw.ts (this file is a test-side input, so it imports nothing from there). */
const RAW_SCHEMA = 'dk.coverage-raw/1';

/**
 * The plan file in a run directory that made the image `sha` (`*.plan.json` whose `output.syx_sha256` is it), if the directory still has it. A run directory
 * is reused or removed after its session, so the plan is copied beside the raw files while it exists: the report makes the runtime's line table from it.
 */
export function planOfImage(runDir: string | undefined, sha: string): string | undefined {
  if (!runDir || !fs.existsSync(runDir)) return undefined;
  for (const name of fs.readdirSync(runDir).filter((n) => n.endsWith('.plan.json'))) {
    const file = path.join(runDir, name);
    try {
      const plan = JSON.parse(fs.readFileSync(file, 'utf8')) as { output?: { syx_sha256?: string } };
      if (plan.output?.syx_sha256 === sha) return file;
    } catch {
      // a file being written, or not a plan: not this image's
    }
  }
  return undefined;
}

/** What `coverage.dump` returned (`EmuClient.coverageDump`). */
interface Dump {
  generation: number;
  hits: number[];
  retired: { generation: number; hits: number[] }[];
}

/** What the daemon answers to `runtime.maps` (docs/CONTROL.md): the running image's ship map as JSON text and the addresses of the resident symbols of the load table. */
interface RuntimeMaps {
  image_sha256: string;
  matches: boolean;
  ship: string;
  symbols: Record<string, number>;
}

/** Raw memory by symbol, as hex: what `patchkit addr --snapshot` decodes into the load table. */
type Snapshot = Record<string, string>;

/** The bytes of a module entry that the load table reads: the magic and the module record (`dkaddrmap::snapshot`). */
const ENTRY_HEAD = 56;
/** The bytes of `dyndsp_info` that the load table reads. */
const INFO_BYTES = 16;
/** The bytes of one provider record. */
const PROVIDER_RECORD = 52;

/**
 * The raw memory of the runtime's module tables: the index, the host directory, the DSP ranges, the DSP info, the providers, and the head of each module entry
 * the index names. It is the read plan of `dkaddrmap::snapshot` (`Loader::reads`, `entry_reads`), and it only reads: decoding is the report's
 * (`patchkit addr --snapshot`, which the report first checks against patchkit's own list for the ship map).
 */
export async function readTables(session: Pick<Session, 'client'>, maps: RuntimeMaps): Promise<Snapshot> {
  const loader = (
    JSON.parse(maps.ship) as {
      key: { loader: { modules: number; dsp?: boolean; providers?: number; rec_ceil?: number } };
    }
  ).key.loader;
  const ceil = Math.max(loader.rec_ceil ?? 0, loader.modules);
  const providers = loader.providers ?? 0;
  const symbol = (name: string) => {
    const at = maps.symbols[name];
    if (at === undefined) throw new Error(`coverage: runtime.maps has no address for ${name}`);
    return at;
  };
  const snapshot: Snapshot = {};
  let directory = new Uint8Array();
  const read = async (symbol: string, len: number, at: number) => {
    const bytes = Buffer.alloc(Math.ceil(len / 4) * 4);
    for (let i = 0; i < bytes.length; i += 4) bytes.writeUInt32BE(await word(session, at + i), i);
    if (symbol === HOST_DIR_SYMBOL) directory = bytes;
    snapshot[symbol] = bytes.subarray(0, len).toString('hex');
    return bytes;
  };
  const index = await read('DKRT_INDEX', 4 * ceil, symbol('DKRT_INDEX'));
  if (loader.dsp || providers > 0) await read(HOST_DIR_SYMBOL, HOST_DIR_BYTES, symbol(HOST_DIR_SYMBOL));
  // The ship map says what the image's loader can hold, the directory what is loaded: a core-only boot has no system package, so its statics are not read.
  const packageStatic = async (symbol: string, len: number, id: number) => {
    let at: number;
    try {
      at = hostAddress(directory, id);
    } catch (e) {
      if (e instanceof HostDirectoryError && e.reason === 'no-package') return;
      throw e;
    }
    await read(symbol, len, at);
  };
  if (loader.dsp) {
    await packageStatic('DKRT_DSP_RANGES', 8 * (ceil + providers), HOST_ID.DSP_RANGES);
    await read('dyndsp_info', INFO_BYTES, symbol('dyndsp_info'));
  }
  if (providers > 0) await packageStatic('DKRT_PROVIDERS', PROVIDER_RECORD * providers, HOST_ID.PROVIDERS);
  for (let k = 0; k * 4 < index.length; k++) {
    const entry = index.readUInt32BE(k * 4);
    if (entry !== 0) await read(`DKRT_ENTRY${k}`, ENTRY_HEAD, entry);
  }
  return snapshot;
}

/** Sorted addresses, delta coded (the first is the address itself): a case runs thousands of them. */
const encode = (sorted: readonly number[]): number[] => sorted.map((a, i) => a - (sorted[i - 1] ?? 0));

/** A client without the coverage calls (a test double of the daemon) has nothing to dump: the recorder skips it, as the session never started a recording on it. */
const recording = (session: Session): boolean => typeof session.client?.coverageDump === 'function';

/**
 * Guest coverage of a run (`DIGI_COVERAGE=1`; docs/TESTING.md "Coverage"). The daemon arms the recording at `Session.start` and again on every runtime it installs, after a snapshot restore. The hits therefore hold the start-up of the runtime, its services and modules only when the load missed the snapshot (`start_used: cold`); a restored start records what runs after the restore. The window carries `start_used` so a cold CI run is not read as a warm local one. The hits survive the reloads of a reusable rig. At each case end (`RigHost.coverage`) this takes
 * the window of the case (`coverage.dump` with reset: the next case records from empty) and writes the raw facts of it: the addresses that ran, per load
 * generation, with the raw memory of the module tables that was read while that generation ran, and a copy of the image's ship map (`runtime.maps` of the daemon: the map and the addresses of the runtime's own tables). It resolves
 * nothing and runs no tool: the report (tools/devtools/coverage) turns the facts into modules, functions and lines, so a change to a report never changes
 * the key of a device test.
 */
export function coverageRecorder(device: Device) {
  let cases = 0;
  /** The tables read while each generation ran (at `mark` and at the case ends): a runtime a reload replaced is decoded with them. */
  const tables = new Map<number, Snapshot[]>();
  const keep = (generation: number, snapshot: Snapshot) => {
    const have = tables.get(generation) ?? tables.set(generation, []).get(generation)!;
    if (!have.some((s) => JSON.stringify(s) === JSON.stringify(snapshot))) have.push(snapshot);
  };
  return {
    /** The table of this moment, for a step that is about to take something out of it (a module unload). */
    async mark(session: Session): Promise<void> {
      if (!recording(session)) return;
      const maps = await session.client.call<RuntimeMaps>('runtime.maps');
      keep((await session.client.coverageDump(false)).generation, await readTables(session, maps));
    },
    async endCase(session: Session): Promise<void> {
      if (!recording(session)) return;
      const maps = await session.client.call<RuntimeMaps>('runtime.maps');
      const image = maps.image_sha256;
      const dump: Dump = await session.client.coverageDump(true);
      const snapshot = await readTables(session, maps);
      keep(dump.generation, snapshot);
      const windows = [
        { generation: dump.generation, current: true, hits: encode(dump.hits), snapshots: tables.get(dump.generation) },
        ...dump.retired.map((g) => ({
          generation: g.generation,
          current: false,
          hits: encode(g.hits),
          snapshots: tables.get(g.generation),
        })),
      ];
      const test = expect.getState();
      const dir = path.join(outDir(), device);
      fs.mkdirSync(dir, { recursive: true });
      const shipCopy = `ship-${image.slice(0, 8)}.addrmap.json`;
      if (!fs.existsSync(path.join(dir, shipCopy))) {
        const tmp = path.join(dir, `${shipCopy}.${process.pid}`);
        fs.writeFileSync(tmp, maps.ship);
        fs.renameSync(tmp, path.join(dir, shipCopy));
      }
      const planCopy = `ship-${image.slice(0, 8)}.plan.json`;
      const plan = fs.existsSync(path.join(dir, planCopy)) ? undefined : planOfImage(session.runDir, image);
      if (plan) {
        const tmp = path.join(dir, `${planCopy}.${process.pid}`);
        fs.copyFileSync(plan, tmp);
        fs.renameSync(tmp, path.join(dir, planCopy));
      }
      const name = test.currentTestName ?? `case-${++cases}`;
      const file = path.basename(test.testPath ?? 'run', '.device.test.ts');
      const slug = `${name.replace(/[^A-Za-z0-9]+/g, '-').slice(0, 60)}-${createHash('sha256').update(name).digest('hex').slice(0, 8)}`;
      fs.writeFileSync(
        path.join(dir, `${file}.${slug}.raw.json`),
        JSON.stringify({
          schema: RAW_SCHEMA,
          device,
          file,
          test: name,
          start_used: String(session.loadResult.start_used),
          image: { syx_sha256: image, ship_map: shipCopy, maps_match: maps.matches },
          windows,
        }),
      );
    },
  };
}
