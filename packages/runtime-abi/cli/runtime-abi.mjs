#!/usr/bin/env node
// Classify the change of the runtime's interface to modules and services between two refs: the runtime as a whole, and
// each service's surface on its own (so a policy filter runs only the dependents of the surface that changed).
//
//     node packages/runtime-abi/cli/runtime-abi.mjs check [--base REF] [--head REF] [--json]   defaults: base origin/main, head HEAD
//
// Prints the classes (none, additive or breaking) and one line per reason; exit 0 whatever the class (a policy filter reads the class, it does not gate on it).
import { fileURLToPath } from 'node:url';
import { gitSource } from '../../../tools/nx/file-at-ref.mjs';
import { checkAbi } from '../src/index.ts';

const root = fileURLToPath(new URL('../../..', import.meta.url));

const args = process.argv.slice(2);
if (args[0] !== 'check') {
  console.error('usage: runtime-abi.mjs check [--base REF] [--head REF] [--json]');
  process.exit(2);
}
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i < 0 ? fallback : args[i + 1];
};

const baseRef = option('--base', 'origin/main');
const headRef = option('--head', 'HEAD');
const { runtime, services } = checkAbi(gitSource(root, baseRef), gitSource(root, headRef));

if (args.includes('--json')) {
  console.log(JSON.stringify({ base: baseRef, head: headRef, runtime, services }, null, 1));
} else {
  console.log(`runtime-abi: runtime ${runtime.class} (${baseRef}..${headRef})`);
  for (const r of runtime.reasons) console.log(`  ${r.class}  ${r.id}: ${r.what}`);
  for (const [name, c] of Object.entries(services).toSorted()) {
    console.log(`runtime-abi: service ${name} ${c.class}`);
    for (const r of c.reasons) console.log(`  ${r.class}  ${r.id}: ${r.what}`);
  }
}
