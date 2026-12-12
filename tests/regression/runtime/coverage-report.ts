import { COVERAGE_SERIES, decodeOffsets } from './coverage-profile.ts';

/** One test's window, read from a `dk.profile/1` that `coverage-recorder.ts` wrote. */
export interface CoverageCase {
  device: string;
  /** The test file (the stem of the profile's file name). */
  file: string;
  test: string;
  /** Function names that ran, per module. */
  hit: Map<string, string[]>;
  /** The offsets of the instructions that ran, per module (from its load address; the runtime of an image, `runtime-<image>`, has absolute addresses). */
  insns: Map<string, number[]>;
  /** The window started from a cold boot: a restored boot skips the runtime's init, so its functions would show as never hit. */
  cold: boolean;
  /** Replaced runtimes of the window whose hits had no load table (counted as unresolved): functions only they ran show as never hit. */
  lostGenerations: number;
}

/** Totals per device and module: the functions of each, from `functions.json`. */
export type FunctionTotals = Map<string, Map<string, string[]>>;

export interface ModuleCoverage {
  module: string;
  functions: number;
  hit: number;
  neverHit: string[];
}

export interface Overlap {
  module: string;
  function: string;
  tests: number;
}

export interface DeviceCoverage {
  modules: ModuleCoverage[];
  tests: { file: string; test: string; hit: number }[];
  /** Tests whose window did not start from a cold boot: the never-hit lists of this device are not to be trusted. */
  notCold: number;
  /** Tests with a replaced runtime that had no load table. */
  withLostGenerations: number;
  /** Functions that at least `minTests` tests ran, most first. */
  overlaps: Overlap[];
}

export interface CoverageReport {
  minTests: number;
  devices: Record<string, DeviceCoverage>;
}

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

/** Merge the windows of many tests into the coverage of each module, the functions each test ran and the functions that many tests run. */
export function aggregate(cases: CoverageCase[], totals: FunctionTotals, minTests = 5): CoverageReport {
  const devices: Record<string, DeviceCoverage> = {};
  for (const device of new Set([...totals.keys(), ...cases.map((c) => c.device)])) {
    const mine = cases.filter((c) => c.device === device);
    const counts = new Map<string, Map<string, number>>();
    for (const c of mine)
      for (const [module, names] of c.hit) {
        const byName = counts.get(module) ?? counts.set(module, new Map()).get(module)!;
        for (const name of new Set(names)) byName.set(name, (byName.get(name) ?? 0) + 1);
      }
    const known = totals.get(device) ?? new Map<string, string[]>();
    const modules = [...new Set([...known.keys(), ...counts.keys()])].sort().map((module): ModuleCoverage => {
      const hit = counts.get(module) ?? new Map<string, number>();
      // a function that ran but is not in the module's map (a name the totals lack) still counts as run
      const all = new Set([...(known.get(module) ?? []), ...hit.keys()]);
      return { module, functions: all.size, hit: hit.size, neverHit: [...all].filter((f) => !hit.has(f)).sort() };
    });
    const overlaps = [...counts].flatMap(([module, byName]) =>
      [...byName].filter(([, n]) => n >= minTests).map(([name, n]): Overlap => ({ module, function: name, tests: n })),
    );
    overlaps.sort(
      (a, b) => b.tests - a.tests || a.module.localeCompare(b.module) || a.function.localeCompare(b.function),
    );
    devices[device] = {
      modules,
      tests: mine.map((c) => ({
        file: c.file,
        test: c.test,
        hit: [...c.hit.values()].reduce((n, names) => n + new Set(names).size, 0),
      })),
      notCold: mine.filter((c) => !c.cold).length,
      withLostGenerations: mine.filter((c) => c.lostGenerations > 0).length,
      overlaps,
    };
  }
  return { minTests, devices };
}

const pct = (hit: number, all: number) => (all === 0 ? '-' : `${((100 * hit) / all).toFixed(0)}%`);

/** The report as Markdown: totals per module with the never-hit lists, the functions each test ran, and the overlaps. `topNever`: names listed per module. */
export function markdown(report: CoverageReport, topNever = 30): string {
  const out: string[] = ['# Guest coverage', ''];
  for (const [device, d] of Object.entries(report.devices)) {
    out.push(
      `## ${device}`,
      '',
      ...(d.notCold > 0
        ? [
            `WARNING: ${d.notCold} of ${d.tests.length} windows did not start from a cold boot; init functions show as never hit.`,
            '',
          ]
        : []),
      ...(d.withLostGenerations > 0
        ? [
            `WARNING: ${d.withLostGenerations} of ${d.tests.length} windows lost the hits of a runtime that a reload replaced (no load table); functions only it ran show as never hit.`,
            '',
          ]
        : []),
      '### Modules',
      '',
      '| module | functions | hit | never hit | covered |',
      '| --- | ---: | ---: | ---: | ---: |',
    );
    for (const m of d.modules)
      out.push(`| ${m.module} | ${m.functions} | ${m.hit} | ${m.neverHit.length} | ${pct(m.hit, m.functions)} |`);
    for (const m of d.modules.filter((x) => x.neverHit.length > 0)) {
      out.push('', `Never hit in ${m.module} (${m.neverHit.length}):`, '');
      out.push(...m.neverHit.slice(0, topNever).map((f) => `- \`${f}\``));
      if (m.neverHit.length > topNever) out.push(`- ... ${m.neverHit.length - topNever} more (see the JSON)`);
    }
    out.push('', '### Tests', '', '| file | test | functions hit |', '| --- | --- | ---: |');
    for (const t of d.tests) out.push(`| ${t.file} | ${t.test} | ${t.hit} |`);
    out.push(
      '',
      `### Functions hit by ${report.minTests} or more tests (${d.overlaps.length})`,
      '',
      '| module | function | tests |',
      '| --- | --- | ---: |',
    );
    for (const o of d.overlaps.slice(0, topNever)) out.push(`| ${o.module} | \`${o.function}\` | ${o.tests} |`);
    out.push('');
  }
  return out.join('\n');
}
