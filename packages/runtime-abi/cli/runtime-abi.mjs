#!/usr/bin/env node
// Classify the change of the runtime's interface to modules and services between two refs: the runtime as a whole, and
// each service's surface on its own (so a policy filter runs only the dependents of the surface that changed).
//
//     node packages/runtime-abi/cli/runtime-abi.mjs check [--base REF] [--head REF] [--json]   defaults: base origin/main, head HEAD
//
// Prints the classes (none, additive or breaking) and one line per reason; exit 0 whatever the class (a policy filter reads the class, it does not gate on it).
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { fileAtRef } from '../../../tools/nx/file-at-ref.mjs';
import { classify, classifyService, readRuntimeInterface, surfaceOf } from '../src/index.ts';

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

const need = (ref, file) => {
  const text = fileAtRef(root, ref, file);
  if (text === undefined) throw new Error(`${file} is not in ${ref}`);
  return text;
};

/** The service manifests of a ref: services/<name>/dks/module.toml with `role = "service"` (test services excluded). */
const manifests = (ref) => {
  const done = spawnSync('git', ['ls-tree', '-r', '--name-only', ref, 'services'], { cwd: root, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(`git ls-tree ${ref} failed: ${done.stderr.trim()}`);
  return done.stdout
    .split('\n')
    .filter((f) => /^services\/[^/]+\/dks\/module\.toml$/.test(f))
    .filter((f) => {
      const { module: m } = parse(need(ref, f));
      return m.role === 'service' && m.category !== 'test';
    });
};

const surfaces = (ref) => {
  const sdk = need(ref, 'sdk/sdk.toml');
  return new Map(manifests(ref).map((f) => [f, surfaceOf(sdk, need(ref, f))]));
};

const baseRef = option('--base', 'origin/main');
const headRef = option('--head', 'HEAD');
const runtime = classify(
  readRuntimeInterface(need(baseRef, 'sdk/sdk.toml'), need(baseRef, 'runtime/core/abi.toml')),
  readRuntimeInterface(need(headRef, 'sdk/sdk.toml'), need(headRef, 'runtime/core/abi.toml')),
);
const baseSurfaces = surfaces(baseRef);
const services = {};
for (const [file, head] of surfaces(headRef)) {
  const base = baseSurfaces.get(file);
  services[head.service] = base
    ? classifyService(base, head)
    : { class: 'additive', reasons: [{ id: head.service, class: 'additive', what: 'new service' }] };
}
for (const [file, base] of baseSurfaces) {
  if (!(base.service in services)) {
    services[base.service] = {
      class: 'breaking',
      reasons: [{ id: base.service, class: 'breaking', what: `service removed (${file})` }],
    };
  }
}

if (args.includes('--json')) {
  console.log(JSON.stringify({ base: baseRef, head: headRef, runtime, services }, null, 1));
} else {
  console.log(`runtime-abi: runtime ${runtime.class} (${baseRef}..${headRef})`);
  for (const r of runtime.reasons) console.log(`  ${r.class}  ${r.id}: ${r.what}`);
  for (const [name, c] of Object.entries(services).sort()) {
    console.log(`runtime-abi: service ${name} ${c.class}`);
    for (const r of c.reasons) console.log(`  ${r.class}  ${r.id}: ${r.what}`);
  }
}
