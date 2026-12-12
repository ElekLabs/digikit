// The per-case `dk.profile/1` files and the `functions.json` lists that `DIGI_COVERAGE=1` device runs write (tests/regression/runtime/coverage-recorder.ts).
import fs from 'node:fs';
import path from 'node:path';
import { COVERAGE_SERIES, decodeOffsets } from '../../../tests/regression/runtime/coverage-profile.ts';

/** One test's window, read from a `dk.profile/1` that `coverage-recorder.ts` wrote. */
export interface CoverageCase {
  device: string;
  /** The test file (the stem of the profile's file name). */
  file: string;
  test: string;
  /** Function names that ran, per module. */
  hit: Map<string, string[]>;
  /** The offsets of the instructions that ran, per module (from its load address; the runtime has none). */
  insns: Map<string, number[]>;
  /** The window started from a cold boot: a restored boot skips the runtime's init, so its functions would show as never hit. */
  cold: boolean;
  /** Replaced runtimes of the window whose hits had no load table (counted as unresolved): functions only they ran show as never hit. */
  lostGenerations: number;
}

/** Totals per device and module: the functions of each, from `functions.json`. */
export type FunctionTotals = Map<string, Map<string, string[]>>;

/** The case a profile describes, or undefined for a profile that carries no coverage series. */
export function caseOfProfile(profile: unknown, file: string): CoverageCase | undefined {
  const p = profile as {
    run?: { target?: string; case_id?: string };
    annotations?: { series?: string; module?: string; hit?: string[]; insns?: number[] }[];
    metrics?: { name?: string; value?: number }[];
  };
  const rows = (p.annotations ?? []).filter((a) => a.series === COVERAGE_SERIES && a.module && a.hit);
  if (!p.run?.target || !p.run.case_id) return undefined;
  return {
    device: p.run.target,
    file,
    test: p.run.case_id,
    hit: new Map(rows.map((a) => [a.module!, a.hit!])),
    insns: new Map(
      (p.annotations ?? [])
        .filter((a) => a.series === COVERAGE_SERIES && a.module && a.insns)
        .map((a) => [a.module!, decodeOffsets(a.insns!)]),
    ),
    cold: p.metrics?.find((m) => m.name === 'coverage.cold_boot')?.value === 1,
    lostGenerations: p.metrics?.find((m) => m.name === 'coverage.lost_generations')?.value ?? 0,
  };
}

function* walk(dir: string): Generator<string> {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else yield p;
  }
}

export function readProfiles(dirs: string[]): { cases: CoverageCase[]; totals: FunctionTotals } {
  const cases: CoverageCase[] = [];
  const totals: FunctionTotals = new Map();
  for (const dir of dirs)
    for (const file of walk(dir)) {
      if (file.endsWith('.profile.json')) {
        const c = caseOfProfile(JSON.parse(fs.readFileSync(file, 'utf8')), path.basename(file).split('.')[0]!);
        if (c) cases.push(c);
      } else if (path.basename(file) === 'functions.json') {
        const device = path.basename(path.dirname(file));
        const into = totals.get(device) ?? totals.set(device, new Map()).get(device)!;
        for (const [module, names] of Object.entries(
          JSON.parse(fs.readFileSync(file, 'utf8')) as Record<string, string[]>,
        ))
          into.set(module, [...new Set([...(into.get(module) ?? []), ...names])].sort());
      }
    }

  return { cases, totals };
}
