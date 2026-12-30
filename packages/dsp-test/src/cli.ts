// The planner of `dsp-motion`: `node packages/dsp-test/src/cli.ts [--quick]` reads declarations as JSON and writes the plans.
import { fileURLToPath } from 'node:url';
import { text } from 'node:stream/consumers';
import baseline from '../baseline.dsp.ts';
import { loadTest, testFiles } from './files.ts';
import type { Declaration } from './module.ts';
import { plansFor } from './plan-for.ts';
import type { DspTest } from './test.ts';

const root = fileURLToPath(new URL('../../..', import.meta.url));
const declared = JSON.parse(await text(process.stdin)) as Declaration[];
const own = new Map<string, DspTest[]>();
for (const { module, dir } of declared)
  if (dir && !own.has(module)) own.set(module, await Promise.all(testFiles(root, dir).map(loadTest)));
const plans = plansFor(declared, process.argv.includes('--quick'), (one) => [baseline, ...(own.get(one.module) ?? [])]);
process.stdout.write(JSON.stringify(plans));
