import { RESOURCE_POOL, type PoolEntry } from '@digi/dk-session';
import { fitPools } from '../../../packages/workbench-core/src/modules/fit-pools.ts';
import { patchkit } from './patchkit.ts';
import {
  fxExpectationsWith,
  GAIN_PAGE_DEFAULTS,
  type FxExpectations,
  type ModuleRange,
  type NeedsJson,
} from './dkm-parse.ts';

export * from './dkm-parse.ts';

/** Offline oracles over a .dkm. The needs and the fit rule are the Rust ones (`patchkit needs|fit`). */

/** What a load of each file takes, from `patchkit needs --json`; throws for a file the loader would refuse. */
export async function needsOf(files: string[]): Promise<NeedsJson[]> {
  const { stdout } = await patchkit(['needs', '--json', ...files]).catch((error: { stdout?: string }) => {
    if (error.stdout) return { stdout: error.stdout };
    throw error;
  });
  const out = JSON.parse(stdout) as Record<string, NeedsJson & { error?: string }>;
  return files.map((file) => {
    if ('error' in out[file]!) throw new Error(`patchkit needs ${file}: ${out[file]!.error}`);
    return out[file]!;
  });
}

/** Does the .dkm import `dk_workbench_register` (or its queries variant), so that its arena block holds the Workbench settings part? Reads the ColdFire import table (header words 0x78 and 0x7c, 32-byte names). */
export function registersUi(bytes: Buffer): boolean {
  const off = bytes.readUInt32BE(0x78);
  const n = bytes.readUInt32BE(0x7c);
  for (let i = 0; i < n; i++) {
    const name = bytes.subarray(off + 32 * i, off + 32 * (i + 1));
    const end = name.indexOf(0);
    if (
      name
        .subarray(0, end < 0 ? 32 : end)
        .toString('latin1')
        .startsWith('dk_workbench_register')
    )
      return true;
  }
  return false;
}

/** `record_bytes` of a .dkm: the claim on the `core` pool `arena` in the USES entry (tag 2: owner hash, pool hash, count) of its tagged keys table (packages/dkheader/src/table.rs); 0 when absent. */
export function recordBytesOf(bytes: Buffer): number {
  const [owner, pool] = RESOURCE_POOL.RECORD_BYTES;
  const TAG_USES = 2;
  const USE_BYTES = 12;
  const keysOff = bytes.readUInt32BE(0x90);
  const keysSize = bytes.readUInt32BE(0x94);
  if (keysSize === 0) return 0;
  const entries = bytes.readUInt16BE(keysOff + 6);
  let at = keysOff + 8;
  for (let i = 0; i < entries; i++) {
    const tag = bytes.readUInt16BE(at);
    const count = bytes.readUInt16BE(at + 2);
    const len = bytes.readUInt32BE(at + 4);
    if (tag === TAG_USES) {
      for (let k = 0; k < count; k++) {
        const item = at + 8 + USE_BYTES * k;
        if (bytes.readUInt32BE(item) === owner && bytes.readUInt32BE(item + 4) === pool)
          return bytes.readUInt32BE(item + 8);
      }
      return 0;
    }
    at += 8 + len;
  }
  return 0;
}

/**
 * The fit rule (`patchkit fit --json -`) for NEEDS against the POOLS of a CAPACITY reply (every pool a sum: the cost pools that draw from the DSP load are not shaped here);
 * EMPTY makes them the pools of a runtime that loaded nothing.
 */
export async function fit(pools: readonly PoolEntry[], needs: NeedsJson[], empty = false) {
  // the words of each pool come from the generated catalogue, as a host builds the request (`fitPools`): the fit text names a pool by its label and title, never by its hash
  const request = { pools: fitPools(pools), needs, empty };
  const { stdout } = await patchkit(['fit', '--json', '-'], { input: JSON.stringify(request) });
  return JSON.parse(stdout);
}

/** Relocation and row oracle of a one-effect module placed at BASE; the needs come from `patchkit needs` at run time. */
export async function fxExpectations(
  file: string,
  base: number,
  pageDefaults = GAIN_PAGE_DEFAULTS,
): Promise<FxExpectations> {
  return fxExpectationsWith(file, base, (await needsOf([file]))[0]!, pageDefaults);
}

/** The DSP ranges of the modules are pairwise disjoint. */
function rangesOk(mods: ModuleRange[]): boolean {
  const rs = mods.filter((m) => m.dsp_len).map((m) => [m.dsp_off, m.dsp_off + m.dsp_len] as const);
  rs.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  return rs.every((r, i) => i === rs.length - 1 || r[1] <= rs[i + 1]![0]);
}

/** Range and native fit oracles of the full FX chain: the last effect against the live capacity, all of them against an empty device. */
export async function chainCheck(snapshot: { modules: ModuleRange[]; capacity: PoolEntry[] }, effectFiles: string[]) {
  const needs = await needsOf(effectFiles);
  return {
    ranges_ok: rangesOk(snapshot.modules),
    live: await fit(snapshot.capacity, [needs.at(-1)!]),
    empty: await fit(snapshot.capacity, needs, true),
  };
}
