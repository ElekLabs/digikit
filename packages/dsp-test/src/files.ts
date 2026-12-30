// The test files of a run, found by their place and name: the baseline, and `tests/dsp/*.dsp.ts` of a module of this
// repository. Test files from anywhere else are not run.
import { readdirSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { DspTest } from './test.ts';

// `tests` holds the fixture modules
const OWN = ['modules', 'sdk', 'tests'];

/** The test files of the module in `dir`, in name order. */
export function testFiles(root: string, dir: string): string[] {
  const [top] = relative(root, dir).split(sep);
  if (!OWN.includes(top ?? '')) return [];
  const folder = join(dir, 'tests', 'dsp');
  let names: string[];
  try {
    names = readdirSync(folder);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return [];
    throw error;
  }
  return names
    .filter((name) => name.endsWith('.dsp.ts'))
    .toSorted()
    .map((name) => join(folder, name));
}

export async function loadTest(file: string): Promise<DspTest> {
  const loaded = (await import(pathToFileURL(file).href)) as { default?: DspTest };
  if (typeof loaded.default?.cases !== 'function') throw new Error(`${file} has no default export of dspTest().`);
  return loaded.default;
}
