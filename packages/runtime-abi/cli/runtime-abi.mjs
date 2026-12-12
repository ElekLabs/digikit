#!/usr/bin/env node
// Classify the change of the runtime's interface to modules and services between a base ref and the working tree's HEAD.
//
//     node packages/runtime-abi/cli/runtime-abi.mjs check [--base REF] [--head REF]   REF defaults: base origin/main, head HEAD
//
// Prints the class (none, additive or breaking) and one line per reason; exit 0 whatever the class (a policy filter reads the class, it does not gate on it).
import { fileURLToPath } from 'node:url';
import { fileAtRef } from '../../../tools/nx/file-at-ref.mjs';
import { classify, readRuntimeInterface } from '../src/index.ts';

const root = fileURLToPath(new URL('../../..', import.meta.url));
const FILES = ['sdk/sdk.toml', 'runtime/core/abi.toml'];

const args = process.argv.slice(2);
if (args[0] !== 'check') {
  console.error('usage: runtime-abi.mjs check [--base REF] [--head REF]');
  process.exit(2);
}
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i < 0 ? fallback : args[i + 1];
};

const snapshot = (ref) => {
  const [sdk, abi] = FILES.map((f) => {
    const text = fileAtRef(root, ref, f);
    if (text === undefined) throw new Error(`${f} is not in ${ref}`);
    return text;
  });
  return readRuntimeInterface(sdk, abi);
};

const baseRef = option('--base', 'origin/main');
const headRef = option('--head', 'HEAD');
const result = classify(snapshot(baseRef), snapshot(headRef));
console.log(`runtime-abi: ${result.class} (${baseRef}..${headRef})`);
for (const r of result.reasons) console.log(`  ${r.class}  ${r.id}: ${r.what}`);
