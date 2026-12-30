// The planner of `dsp-motion`: `node packages/dsp-test/src/cli.ts [--quick]` reads declarations as JSON and writes the plans.
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { text } from 'node:stream/consumers';
import baseline from '../baseline.dsp.ts';
import { loadTest, testFiles } from './files.ts';
import type { Declaration } from './module.ts';
import { moduleFolderOf, plansFor } from './plan-for.ts';
import type { DspTest } from './test.ts';

const root = fileURLToPath(new URL('../../..', import.meta.url));
const declared = JSON.parse(await text(process.stdin)) as Declaration[];
const folders = new Set(declared.map((one) => one.folder));
const files: Record<string, DspTest> = {};
for (const file of testFiles(root))
  if (folders.has(moduleFolderOf(file))) files[file] = await loadTest(path.join(root, file));
process.stdout.write(JSON.stringify(plansFor(declared, process.argv.includes('--quick'), baseline, files)));
