/**
 * The Vitest entry of a module's sound checks: `rigSuite(import.meta.dirname)` in
 * modules/<kind>/<author>/<name>/tests/rig.rig.test.ts runs the DSP test files of the module (`dsp/*.dsp.ts`, through
 * `dsp-motion`; packages/dsp-test).
 */
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { moduleIdOfDir } from './spec.ts';
import { runTestFiles } from './test-files.ts';

export function rigSuite(testsDir: string): void {
  const module = moduleIdOfDir(path.dirname(testsDir));
  const files = readdirSync(path.join(testsDir, 'dsp')).filter((file) => file.endsWith('.dsp.ts'));
  // the limit is a guard against a hang: the longest module runs for a few minutes on a busy host
  it(`${module}: DSP test files`, { timeout: 1_800_000 }, () => {
    expect(files.length, 'the module has no test file').toBeGreaterThan(0);
    const run = runTestFiles(module);
    expect(run.failed, run.output).toBe(false);
  });
}
