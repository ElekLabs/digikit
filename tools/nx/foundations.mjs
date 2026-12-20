// The foundations of the device tests: the TypeScript files that more than `fanOutLimit` (config/gate.json) device test files import
// (the dk-session library, the harness, the shared kits). Nx cannot tell a change that every test sees from one a few tests see, so the
// graph says it once, here:
//   - no device test target holds a foundation as an input (device-test-keys.mjs `deviceInputs`), so a foundation edit reaches no device run
//     and selects none of its importers;
//   - EXCEPT the provers: the device runs of the basic device check and of the harness canary (`PROVER_CHECKS`) hold every foundation, so a
//     foundation edit reruns them for real instead of replaying a pass (`proverRuns`, `fileTargets` in device-tests.mjs);
//   - the checks of `gate-device-check-basic` hold them instead: the device check of the changed foundations is what `affected` reaches
//     (`checkTargets`), the basic device check for product code and the canary of the `harness` group for test code (docs/TESTING.md "Foundations").
// The walk is the one the cache keys use (ts-imports.mjs, a barrel followed whole); the set is computed once per graph build.
import { globSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { FAN_OUT_LIMIT, HARNESS_GROUPS } from './device-owners.mjs';
import { isTestCode } from './test-source.mjs';
import { testImportInputs } from './ts-imports.mjs';

const WS = '{workspaceRoot}/';
const cache = new WeakMap();

/** The foundations as `{workspaceRoot}/<path>` strings, as `importInputs` (the closure function of ts-imports.mjs) names files. */
export const foundationFiles = (workspaceRoot, importInputs, limit = FAN_OUT_LIMIT) => {
  if (cache.has(importInputs)) return cache.get(importInputs);
  const tests = globSync('**/*.device.test.ts', {
    cwd: workspaceRoot,
    exclude: (path) => ['node_modules', 'dist', 'out', '.git', '.nx'].includes(basename(path)),
  }).filter((f) => !f.endsWith('.manual.device.test.ts'));
  const count = new Map();
  for (const test of tests)
    for (const file of importInputs([test]))
      if (!file.endsWith('.device.test.ts')) count.set(file, (count.get(file) ?? 0) + 1);
  const found = new Set([...count].filter(([file, n]) => n > limit && /\.tsx?$/.test(file)).map(([file]) => file));
  cache.set(importInputs, found);
  return found;
};

/** The foundations of the checkout at `workspaceRoot`, from a fresh walk (the read audit and the key check have no plugin walk to share). */
export const foundationsOf = (workspaceRoot) =>
  foundationFiles(workspaceRoot, testImportInputs(workspaceRoot, { whole: true }));

/** The inputs of the device check targets of `gate-device-check-basic`: what a change of a foundation reaches.
 * `device` (the basic device check) holds the product foundations; the check of each harness group holds the files of the group, and the canary
 * (the `harness` group) also the test-code foundations. A check is reached by its own input or by a device run it waits for. */
export const checkTargets = (foundations, canary = 'harness') => {
  const files = [...foundations].toSorted();
  const product = files.filter((f) => !isTestCode(f.slice(WS.length)));
  const testCode = files.filter((f) => isTestCode(f.slice(WS.length)));
  return {
    device: { inputs: product },
    ...Object.fromEntries(
      HARNESS_GROUPS.map((g) => [
        g.deviceCheck,
        { inputs: [...g.files.map((f) => `${WS}${f}`), ...(g.name === canary ? testCode : [])] },
      ]),
    ),
  };
};

/** The checks of `gate-device-check-basic` that prove a foundation change: the basic device check and the harness canary. */
export const PROVER_CHECKS = ['device', 'harness-device-check'];
const GATE_PROJECT = 'tools/gate/device-check-basic/project.json';

/** The device test files the provers run, as `Map<project name, Set<file stem> | null>` (null: every file of the project, the single-file form
 * `test-device--<device>`). The one reader of the declaration: the keys of those files hold every foundation (device-tests.mjs), `check-keys.mjs` checks it. */
export const proverRuns = (workspaceRoot) => {
  const targets = JSON.parse(readFileSync(join(workspaceRoot, GATE_PROJECT), 'utf8')).targets;
  const runs = new Map();
  for (const check of PROVER_CHECKS) {
    if (!targets[check]) throw new Error(`${GATE_PROJECT}: no target ${check}`);
    for (const { projects, target } of targets[check].dependsOn ?? []) {
      const stem = /^test-device--(.+)--[a-z0-9]+$/.exec(target)?.[1] ?? null;
      if (!stem && !/^test-device--[a-z0-9]+$/.test(target)) continue; // not a device run (a conformance cell)
      for (const project of projects ?? []) {
        if (stem === null || runs.get(project) === null) runs.set(project, null);
        else runs.set(project, new Set([...(runs.get(project) ?? []), stem]));
      }
    }
  }
  return runs;
};

/** Whether the device test `file` (relative to the project `name`) is run by a prover. */
export const isProverFile = (runs, name, file) => {
  if (!runs.has(name)) return false;
  const stems = runs.get(name);
  return stems === null || stems.has(basename(file).replace(/\.device\.test\.ts$/, ''));
};
