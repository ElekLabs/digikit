// The guest coverage of many tests by function: totals per module with the never-hit lists, the functions each test ran, and the overlaps.
import type { CoverageCase, FunctionTotals } from './profiles.ts';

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
  tests: { file: string; test: string; hit: number; startUsed: string }[];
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
    const modules = [...new Set([...known.keys(), ...counts.keys()])].toSorted().map((module): ModuleCoverage => {
      const hit = counts.get(module) ?? new Map<string, number>();
      // a function that ran but is not in the module's map (a name the totals lack) still counts as run
      const all = new Set([...(known.get(module) ?? []), ...hit.keys()]);
      return { module, functions: all.size, hit: hit.size, neverHit: [...all].filter((f) => !hit.has(f)).toSorted() };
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
        startUsed: c.startUsed,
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
            `WARNING: ${d.notCold} of ${d.tests.length} windows restored a snapshot instead of booting (boot and init are recorded only on a snapshot miss); init functions show as never hit, and a cold CI run is not comparable with a warm local one.`,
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
    out.push('', '### Tests', '', '| file | test | start | functions hit |', '| --- | --- | --- | ---: |');
    for (const t of d.tests) out.push(`| ${t.file} | ${t.test} | ${t.startUsed} | ${t.hit} |`);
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
