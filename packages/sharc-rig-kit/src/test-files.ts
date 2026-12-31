/** The DSP test files of a module (`tests/dsp/*.dsp.ts`), run by `dsp-motion` (`dsp-quality:build`). */
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ROOT } from './rig.ts';

/** Run the test files of `module`; `output` names each case and why it failed. */
export function runTestFiles(module: string): { failed: boolean; output: string } {
  const binary = path.join(ROOT, 'dist/bin/dsp-motion');
  const cores = path.join(ROOT, 'dist/dsp-motion/cores.json');
  if (!existsSync(binary) || !existsSync(cores))
    throw new Error('dsp-motion is not built: run `pnpm nx:pilot run dsp-quality:build`.');
  const run = spawnSync(binary, ['--tests', module], {
    cwd: ROOT,
    env: {
      ...process.env,
      // the fixture modules are not in the module library by themselves
      PATCHKIT_MODULES: process.env.PATCHKIT_MODULES ?? path.join(ROOT, 'tests/fixtures/modules'),
      ...(JSON.parse(readFileSync(cores, 'utf8')) as Record<string, string>),
    },
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
  });
  if (run.error) throw run.error;
  return { failed: run.status !== 0, output: `${run.stdout}${run.stderr}` };
}
