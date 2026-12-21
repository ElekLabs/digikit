// Line coverage of the guest code from the per-case profiles: the instructions a case ran (module-relative offsets), placed on source lines by the
// line table of the module (`patchkit lines`) and on functions by its address map.
import fs from 'node:fs';
import path from 'node:path';
import { readAddrMap } from '../addrmap-file.ts';
import type { CoverageCase } from './profiles.ts';
import { isFunction, type MapEntry } from './map-entry.ts';
import { fileCoverage, type Coverage } from './lcov.ts';
import { hitLines, instrumentedLines, lineAt, placedCount, type LinesFile, type LineSets } from './line-table.ts';

export interface DeviceLineInputs {
  /** Where `patchkit lines` wrote `<module id with / as ->.lines.json`. */
  linesDir: string;
  /** The module map `pack --addrmap` wrote for a device (`dist/modules/<device>/<leaf>.addrmap.json`). */
  mapFile: (device: string, module: string) => string;
}

/** The line table file of a module: `<id>.<device>.lines.json` when the module has several objects (the table holds those of that device), else `<id>.lines.json`. */
export const linesFileOf = (dir: string, module: string, device?: string) => {
  const base = module.replaceAll('/', '-');
  const own = device ? path.join(dir, `${base}.${device}.lines.json`) : undefined;
  return own && fs.existsSync(own) ? own : path.join(dir, `${base}.lines.json`);
};

export interface DeviceLines {
  /** Every line that has code in a module with a line table, hit or not (lines with count 0), and the functions among them. */
  coverage: Coverage;
  /** The lines each case ran. */
  perCase: Map<CoverageCase, LineSets>;
  /** Modules some case ran that have no line table: their lines are missing from the report. */
  withoutLines: string[];
  /** Per module with a table: the instructions the cases ran (summed over cases) and how many of them have a line. A table that places few of them is as good as none. */
  attribution: Map<string, { ran: number; placed: number }>;
}

const readJson = <T>(file: string): T | undefined =>
  fs.existsSync(file) ? (JSON.parse(fs.readFileSync(file, 'utf8')) as T) : undefined;

/** Lines hit are counted in cases: a line's count is the number of cases that ran it. */
export function deviceLines(cases: CoverageCase[], inputs: DeviceLineInputs): DeviceLines {
  const tables = new Map<string, LinesFile | undefined>();
  const tableOf = (module: string, device: string) => {
    const key = `${device}\0${module}`;
    return (
      tables.get(key) ?? tables.set(key, readJson<LinesFile>(linesFileOf(inputs.linesDir, module, device))).get(key)
    );
  };
  const coverage: Coverage = new Map();
  const perCase = new Map<CoverageCase, LineSets>();
  const withoutLines = new Set<string>();
  const attribution = new Map<string, { ran: number; placed: number }>();
  const functions = new Map<string, { entry: MapEntry; file: string; line: number }[]>();
  const functionsOf = (device: string, module: string, table: LinesFile) => {
    const key = `${device}\0${module}`;
    if (!functions.has(key)) {
      const mapFile = inputs.mapFile(device, module);
      const map = fs.existsSync(mapFile) ? readAddrMap<{ entries: MapEntry[] }>(mapFile) : undefined;
      functions.set(
        key,
        (map?.entries ?? []).filter(isFunction).flatMap((entry) => {
          const at = lineAt(table, entry.addr);
          return at ? [{ entry, ...at }] : [];
        }),
      );
    }
    return functions.get(key)!;
  };
  for (const c of cases) {
    const mine: LineSets = new Map();
    perCase.set(c, mine);
    for (const [module, offsets] of c.insns) {
      const table = tableOf(module, c.device);
      if (!table) {
        withoutLines.add(module);
        continue;
      }
      const share = attribution.get(module) ?? attribution.set(module, { ran: 0, placed: 0 }).get(module)!;
      share.ran += offsets.length;
      share.placed += placedCount(table, offsets);
      for (const [file, lines] of instrumentedLines(table)) {
        const into = fileCoverage(coverage, file).lines;
        for (const line of lines) if (!into.has(line)) into.set(line, 0);
      }
      for (const [file, lines] of hitLines(table, offsets)) {
        const into = fileCoverage(coverage, file).lines;
        for (const line of lines) into.set(line, (into.get(line) ?? 0) + 1);
        const set = mine.get(file) ?? mine.set(file, new Set()).get(file)!;
        for (const line of lines) set.add(line);
      }
      const sorted = offsets;
      for (const f of functionsOf(c.device, module, table)) {
        const into = fileCoverage(coverage, f.file).functions;
        const ran = sorted.some((o) => o >= f.entry.addr && o < f.entry.addr + f.entry.size);
        into.set(f.entry.name, { line: f.line, count: (into.get(f.entry.name)?.count ?? 0) + (ran ? 1 : 0) });
      }
    }
  }
  return { coverage, perCase, withoutLines: [...withoutLines].toSorted(), attribution };
}
