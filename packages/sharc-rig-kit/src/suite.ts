/**
 * The Vitest entry of a module's sound checks: `rigSuite(import.meta.dirname)` in modules/<kind>/<author>/<name>/tests/rig.rig.test.ts runs the DSP test files
 * of the module (`dsp/*.dsp.ts`, through `dsp-motion`; packages/dsp-test) and every `rig/*.toml` there.
 * With `DIGI_RIG_PIN=1` it runs no checks: it writes the `same-as` pins, the fingerprints and the local cache of the pinned output (the re-pin step).
 * With `DIGI_RIG_REPORT=1` it runs no checks: it writes `out/rig/<case>/{out.wav,ref.wav,plot.png}` and prints one verdict per case (docs/TESTING.md "Classifying a changed pin").
 */
import { existsSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { FILTER_CASES, runFilterCase, type FilterClaim } from './filter-cases.ts';
import type { FilterSpec } from './filter.ts';
import { loadRigFile, pinRigFile, reportRigFile, runRigFile } from './soundcheck.ts';
import { moduleIdOfDir } from './spec.ts';
import { runTestFiles } from './test-files.ts';

export function rigSuite(testsDir: string): void {
  const module = moduleIdOfDir(path.dirname(testsDir));
  const listed = (folder: string, end: string) =>
    existsSync(folder)
      ? readdirSync(folder)
          .filter((f) => f.endsWith(end))
          .toSorted()
      : [];
  if (listed(path.join(testsDir, 'dsp'), '.dsp.ts').length)
    // the limit is a guard against a hang: the longest module runs for a few minutes on a busy host
    it(`${module}: DSP test files`, { timeout: 1_800_000 }, () => {
      const run = runTestFiles(module);
      expect(run.failed, run.output).toBe(false);
    });
  const dir = path.join(testsDir, 'rig');
  for (const name of listed(dir, '.toml')) {
    const file = path.join(dir, name);
    if (process.env.DIGI_RIG_REPORT === '1') {
      it(`${module} ${name}: report`, async () => {
        const text = (await reportRigFile(module, file)).join('\n');
        writeFileSync(
          path.join(process.env.DIGI_RIG_REPORT_FILE ?? path.join(tmpdir(), 'rig-report.txt')),
          `${text}\n`,
          { flag: 'a' },
        );
        console.log(text);
      });
      continue;
    }
    if (process.env.DIGI_RIG_PIN === '1') {
      it(`${module} ${name}: write the pins`, async () => {
        for (const line of await pinRigFile(module, file)) console.log(`pin ${line}`);
      });
      continue;
    }
    describe(`${module} ${name}`, () => {
      const cases = loadRigFile(file).case.map((c) => c.name);
      for (const caseName of cases)
        it(caseName, async () => {
          const mine = await runRigFile(module, file, { only: caseName });
          const bad = mine.filter((r) => !r.ok);
          expect(mine.length, `${caseName}: nothing was checked`).toBeGreaterThan(0);
          if (bad.length) expect.fail(bad.map((r) => `  [${r.device}] ${r.kind}: ${r.message}`).join('\n'));
        });
    });
  }
}

/** The common cases of a filter (filter-cases.ts), one test each, with the filter's cost claim. */
export function filterSuite(label: string, spec: FilterSpec, claim: FilterClaim): void {
  describe(`${label}: the common filter cases`, () => {
    for (const name of Object.keys(FILTER_CASES))
      it(name, async () => {
        const worst = await runFilterCase(spec, name, claim);
        console.log(`${label} ${name}: coef ${worst.coef}, process ${worst.process} instructions at most`);
      });
  });
}
