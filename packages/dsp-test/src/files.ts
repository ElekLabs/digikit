// The DSP test files of the modules of this repository, found by their place and name. Test files from anywhere else are
// not run. The command line loads them with `loadTest`; the app's build puts them into the UI.
import { globSync } from 'node:fs';
import { sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { DspTest } from './test.ts';

/** Where a module of this repository can be. `tests` holds the fixture modules. */
const MODULES = ['modules/*/*/*', 'sdk/templates/*', 'tests/fixtures/modules/*'];

/** The test files under `root`, as paths from it with `/`, in name order. */
export function testFiles(root: string): string[] {
  const found = globSync(
    MODULES.map((module) => `${module}/tests/dsp/*.dsp.ts`),
    { cwd: root },
  );
  return found.map((file) => file.split(sep).join('/')).toSorted();
}

export async function loadTest(file: string): Promise<DspTest> {
  const loaded = (await import(pathToFileURL(file).href)) as { default?: DspTest };
  if (typeof loaded.default?.cases !== 'function') throw new Error(`${file} has no default export of dspTest().`);
  return loaded.default;
}
