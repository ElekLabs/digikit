// What the per-case line coverage says about the tests (a candidate signal, not proof): which lines only one device test reaches, and which lines a
// device test shares with a lower level.
import type { LineSets } from './line-table.ts';

/** A line as `file:line`. */
export type LineKey = string;

export interface AuditCase {
  device: string;
  file: string;
  test: string;
  /** The guest lines the case ran. */
  lines: LineSets;
}

export interface AuditOptions {
  /** Test files (by name) whose lines also count as baseline: the boot and smoke tests. The lines every case of a device ran are baseline anyway. */
  baselineFiles?: RegExp;
  /** A test with this many unique lines or fewer is a candidate to merge or drop. */
  minUnique: number;
  /** The lines each lower level (`unit`, `integration`) covered, repository-relative. */
  lower: Map<string, LineSets>;
}

export interface TestAudit {
  device: string;
  file: string;
  test: string;
  lines: number;
  /** Lines beyond the baseline. */
  beyondBaseline: number;
  /** Lines beyond the baseline that no other test of the device ran. */
  unique: number;
  /** Lines beyond the baseline that a lower level covers too. */
  lowerCovered: number;
  flags: ('merge-or-drop' | 'move-down')[];
}

export interface FileOverlap {
  file: string;
  device: number;
  /** Per lower level: the lines of this file both it and the device ran. */
  both: Record<string, number>;
}

export interface Audit {
  options: { minUnique: number; baselineFiles?: string };
  /** Lines in the baseline, per device. */
  baseline: Record<string, number>;
  tests: TestAudit[];
  overlap: FileOverlap[];
}

const keys = (sets: LineSets): Set<LineKey> => {
  const out = new Set<LineKey>();
  for (const [file, lines] of sets) for (const line of lines) out.add(`${file}:${line}`);
  return out;
};

export function audit(cases: AuditCase[], options: AuditOptions): Audit {
  const lower = new Map([...options.lower].map(([level, sets]) => [level, keys(sets)]));
  const anyLower = new Set([...lower.values()].flatMap((s) => [...s]));
  const tests: TestAudit[] = [];
  const baseline: Record<string, number> = {};
  const deviceFiles = new Map<string, Set<LineKey>>();
  for (const device of new Set(cases.map((c) => c.device))) {
    const mine = cases.filter((c) => c.device === device).map((c) => ({ c, set: keys(c.lines) }));
    const base = new Set<LineKey>();
    if (mine.length > 1) for (const k of mine[0]!.set) if (mine.every((m) => m.set.has(k))) base.add(k);
    for (const m of mine) if (options.baselineFiles?.test(m.c.file)) for (const k of m.set) base.add(k);
    baseline[device] = base.size;
    const owners = new Map<LineKey, number>();
    for (const m of mine) for (const k of m.set) if (!base.has(k)) owners.set(k, (owners.get(k) ?? 0) + 1);
    deviceFiles.set(device, new Set(mine.flatMap((m) => [...m.set])));
    for (const { c, set } of mine) {
      const beyond = [...set].filter((k) => !base.has(k));
      const unique = beyond.filter((k) => owners.get(k) === 1).length;
      const lowerCovered = beyond.filter((k) => anyLower.has(k)).length;
      const flags: TestAudit['flags'] = [];
      if (mine.length > 1 && unique <= options.minUnique) flags.push('merge-or-drop');
      if (beyond.length > 0 && lowerCovered === beyond.length) flags.push('move-down');
      tests.push({
        device,
        file: c.file,
        test: c.test,
        lines: set.size,
        beyondBaseline: beyond.length,
        unique,
        lowerCovered,
        flags,
      });
    }
  }
  const everyDevice = new Set([...deviceFiles.values()].flatMap((s) => [...s]));
  const perFile = new Map<string, FileOverlap>();
  for (const k of everyDevice) {
    const file = k.slice(0, k.lastIndexOf(':'));
    const row = perFile.get(file) ?? perFile.set(file, { file, device: 0, both: {} }).get(file)!;
    row.device++;
    for (const [level, set] of lower) if (set.has(k)) row.both[level] = (row.both[level] ?? 0) + 1;
  }
  const overlap = [...perFile.values()]
    .filter((r) => Object.keys(r.both).length > 0)
    .sort(
      (a, b) => Object.values(b.both).reduce((n, v) => n + v, 0) - Object.values(a.both).reduce((n, v) => n + v, 0),
    );
  return {
    options: { minUnique: options.minUnique, baselineFiles: options.baselineFiles?.source },
    baseline,
    tests: tests.sort((a, b) => a.unique - b.unique || a.file.localeCompare(b.file) || a.test.localeCompare(b.test)),
    overlap,
  };
}
