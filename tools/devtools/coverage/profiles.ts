// The cases and function lists of the raw files that `DIGI_COVERAGE=1` device runs write (tests/regression/runtime/coverage-recorder.ts), resolved.
import path from 'node:path';
import { readRawFiles } from './raw.ts';
import { functionsOf, resolveCase, type CoverageCase, type Tools } from './resolve.ts';

export type { CoverageCase, Tools } from './resolve.ts';

/** Totals per device and module: the functions of each, from the ship maps and the module maps. */
export type FunctionTotals = Map<string, Map<string, string[]>>;

export interface Profiles {
  cases: CoverageCase[];
  totals: FunctionTotals;
  /** The ship map copy of each image, by the first 8 hex digits of its sha256 (`runtime-<8 hex digits>` is the runtime of that image). */
  ships: Map<string, string>;
}

export function readProfiles(dirs: string[], tools: Tools): Profiles {
  const cases: CoverageCase[] = [];
  const totals: FunctionTotals = new Map();
  const ships = new Map<string, string>();
  for (const rf of readRawFiles(dirs)) {
    const { c, moduleMaps } = resolveCase(rf, tools);
    cases.push(c);
    ships.set(rf.raw.image.syx_sha256.slice(0, 8), path.join(path.dirname(rf.file), rf.raw.image.ship_map));
    const into = totals.get(c.device) ?? totals.set(c.device, new Map()).get(c.device)!;
    for (const [module, names] of functionsOf(path.join(path.dirname(rf.file), rf.raw.image.ship_map), moduleMaps))
      into.set(module, [...new Set([...(into.get(module) ?? []), ...names])].toSorted());
  }
  return { cases, totals, ships };
}
