// Check (the `device-keys` target of the workspace project, which `lint` depends on): the cache key of every device-test device run names the files the
// test reads, so an edit of one of them cannot leave a cached result in place.
// On the resolved project graph (`nx graph`), for each `test-device--<file>--<device>` target:
//  - the test file itself is an input;
//  - each path its runtimeAcceptance record lists in `sources` is an input (as written, or covered by a glob of the key; a driver package
//    file counts only when it holds device facts, like the imports below);
//  - each file in the relative-import closure of the test file is an input, except the driver packages that only the full key holds
//    (`withoutDriver` in tools/nx/device-test-keys.mjs; the files that hold device facts stay).
// Every `dependentTasksOutputFiles` pattern in the inputs of a device-test target (a device run, the no-op parent, a conformance cell) matches a file output
// a task of its dependency closure declares (tools/nx/output-patterns.mjs): Nx hashes nothing for a pattern that matches no output, so a mistyped glob leaves the key silently without the bytes.
// It also checks that the devices a runtimeAcceptance record declares are the ones the test source pins, and that the test-source exclusions of nx.json and of the `moduleUnderTestFiles` input of a module are the ones the rule derives.
// The closure here is read with a plain regular expression, not with `tools/nx/ts-imports.mjs` that builds the key, so a fault of that
// reader shows. Run it through its Nx task (`pnpm nx:pilot run workspace:device-keys`): that is the supported entry point; it reads the graph the Nx run cached (tools/nx/project-graph.mjs).
import { execFileSync } from 'node:child_process';
import { existsSync, globSync, readFileSync } from 'node:fs';
import { dirname, join, matchesGlob, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readTaskGraph } from './project-graph.mjs';
import { outputPatternProblems } from './output-patterns.mjs';
import {
  moduleUnderTestFilesInput,
  MODULE_UNDER_TEST_FILES,
  VITEST_SETUP,
  withoutDriver,
} from './device-test-keys.mjs';
import { DEVICES, groupImporters, HARNESS_GROUPS, harnessGroupOf as harnessGroupName } from './device-owners.mjs';
import { pinned } from './device-pins.mjs';
import { defaultDevices, recordDevices } from './device-tests.mjs';
import { capabilityReads } from './capability-reads.mjs';
import { HARNESS_CAPABILITIES } from './device-tables.mjs';
import { moduleManifests, packDevices } from './module-manifests.mjs';
import { notBuildFiles } from './not-build-inputs.mjs';
import { testSourceGlobs } from './test-source.mjs';
import { closureFiles, testImportInputs, trackedImporters } from './ts-imports.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const WS = '{workspaceRoot}/';

const { nodes, dependencies } = readTaskGraph(root);

const IMPORT = /(?:\bfrom\s*|\bimport\s*\(?\s*)['"](\.{1,2}\/[^'"]+)['"]/g;
const resolveImport = (from, spec) => {
  const base = resolve(dirname(from), spec.replace(/\.js$/, ''));
  return [base, `${base}.ts`, `${base}.tsx`, join(base, 'index.ts')].find((p) => existsSync(p) && /\.tsx?$/.test(p));
};
// The files a TypeScript file reaches through relative imports (the file itself included), as paths relative to the repository.
const closure = (start) => {
  const seen = new Set();
  const visit = (abs) => {
    if (seen.has(abs)) return;
    seen.add(abs);
    for (const m of readFileSync(abs, 'utf8').matchAll(IMPORT)) {
      const next = resolveImport(abs, m[1]);
      if (next) visit(next);
    }
  };
  visit(start);
  return [...seen].map((p) => relative(root, p));
};

const covers = (inputs, project, rel) => {
  const globs = inputs
    .filter((i) => typeof i === 'string' && i.includes('/'))
    .map((i) => i.replace('{projectRoot}', project));
  const test = (g) => matchesGlob(rel, g.replace(WS, '').replace(/^!/, ''));
  return globs.filter((g) => g.startsWith(WS)).some(test) && !globs.filter((g) => g.startsWith(`!${WS}`)).some(test);
};

const problems = [];
let checked = 0;

for (const problem of outputPatternProblems(nodes, dependencies)) problems.push(problem);

// The static `production` input of nx.json cannot import the test-source rule (config/test-source-patterns.json): its exclusions are the
// derived list, nothing missing, nothing extra; the `moduleUnderTestFiles` input of a module (the files of a module under test of a device test) derives the same list for the files of the module under test.
const same = (what, have, want) => {
  const missing = [...want].filter((g) => !have.includes(g));
  const extra = have.filter((g) => !want.has(g));
  if (missing.length || extra.length || have.length !== new Set(have).size)
    problems.push(`${what}: missing ${JSON.stringify(missing)}, extra ${JSON.stringify(extra)}`);
};
const production = JSON.parse(readFileSync(join(root, 'nx.json'), 'utf8')).namedInputs.production;
same(
  'nx.json namedInputs.production',
  production.filter((g) => g.startsWith('!')),
  new Set([...notBuildFiles('{projectRoot}'), ...testSourceGlobs('{projectRoot}')]),
);
const notBuild = new Set(notBuildFiles('{projectRoot}'));
same(
  'moduleUnderTestFiles',
  moduleUnderTestFilesInput('modules/x', root).namedInputs[MODULE_UNDER_TEST_FILES].filter(
    (g) => g.startsWith('!') && g.includes('/**/') && !notBuild.has(g),
  ),
  new Set(testSourceGlobs('{projectRoot}')),
);
for (const [name, node] of Object.entries(nodes)) {
  const records = node.data.metadata?.runtimeAcceptance ?? [];
  const project = node.data.root;
  for (const record of records) {
    for (const file of record.files ?? []) {
      const test = join(project, file);
      const stem = file.replace(/^.*\//, '').replace(/\.device\.test\.ts$/, '');
      const wanted = [
        test,
        ...(existsSync(join(root, test)) ? closure(join(root, test)) : []),
        ...(record.sources ?? []),
      ]
        .map((p) => `${WS}${p}`)
        .filter((p, i, all) => all.indexOf(p) === i);
      // the driver packages are left out of the merge and narrow keys by design, also when a record lists one in `sources`
      const wantedPaths = withoutDriver(wanted).map((p) => p.slice(WS.length));
      for (const target of Object.keys(node.data.targets)) {
        if (!new RegExp(`^test-device--${stem.replace(/\W/g, '\\W')}--[a-z0-9]+$`).test(target)) continue;
        checked++;
        const inputs = node.data.targets[target].inputs ?? [];
        for (const path of wantedPaths) {
          const literal = inputs.includes(`${WS}${path}`);
          if (!literal && !covers(inputs, project, path)) problems.push(`${name}:${target}: ${path} is no input`);
        }
      }
    }
  }
}

// The devices a record declares agree with what the test source pins: a file that the source pins to one device and the record leaves on all
// queues an empty device run, and a record that drops a device the source runs loses that coverage.
const testFiles = execFileSync('git', ['ls-files', '*.device.test.ts'], { cwd: root, encoding: 'utf8' })
  .split('\n')
  .filter((f) => f && !f.endsWith('.manual.device.test.ts'));
for (const file of testFiles) {
  let dir = file;
  let project;
  for (;;) {
    dir = dir.includes('/') ? dir.slice(0, dir.lastIndexOf('/')) : '';
    try {
      project = JSON.parse(readFileSync(join(root, dir, 'project.json'), 'utf8'));
      break;
    } catch {
      if (!dir) break;
    }
  }
  const rel = file.slice(dir.length + 1);
  const declared = (project?.metadata?.runtimeAcceptance ?? []).find((rec) => rec.files?.includes(rel))?.devices;
  const declaredList = recordDevices(declared, root, file);
  const source = readFileSync(join(root, file), 'utf8');
  const { pins, partial } = pinned(source, DEVICES);
  // a file whose source pins a device in only some tests, or several devices, is left on both (or lists several devices)
  const expected = pins.size === 1 && !partial ? [...pins] : undefined;
  // a selector over device data (`where`) names its devices itself: a source that pins none (it walks the selected devices) needs no list
  // while the selection stays a subset; a selector that yields every device is a list on all, as written below
  if (declared && !Array.isArray(declared) && pins.size === 0 && declaredList.length < DEVICES.length) continue;
  if (JSON.stringify(declaredList?.length === DEVICES.length ? undefined : declaredList) !== JSON.stringify(expected))
    problems.push(
      `${file}: its source pins ${JSON.stringify([...pins])}, its record declares devices ${JSON.stringify(declared)}`,
    );
}

// The capabilities a record declares (`capabilities`, device-tables.mjs) are the ones its import closure reads through the typed reader of the device data
// (`deviceProfile(device).capabilities.<name>`), in both directions: a read nobody declared would leave a change of that capability to the basic device check
// alone, and a declared name nothing reads would select the test for nothing. The harness (`packages/test-support`) reads the names of HARNESS_CAPABILITIES for
// every record; the reader of the device files (`packages/devices`) is no read of its own. A read no name can be told from (a destructuring, an index, the table
// passed on) fails: read it as `.capabilities.<name>`.
{
  const HARNESS = 'packages/test-support/';
  const importInputs = testImportInputs(root);
  const harnessReads = new Set();
  const readsOf = new Map(); // file -> { names, opaque }
  const scan = (file) => {
    if (!readsOf.has(file))
      readsOf.set(
        file,
        file.startsWith('packages/devices/') || !existsSync(join(root, file))
          ? { names: new Set(), opaque: [] }
          : capabilityReads(readFileSync(join(root, file), 'utf8')),
      );
    return readsOf.get(file);
  };
  for (const node of Object.values(nodes)) {
    for (const record of node.data.metadata?.runtimeAcceptance ?? []) {
      const own = new Set();
      // The test files, the TypeScript files of the record's `sources` globs (the key holds them) and the Vitest setup file every run loads.
      const sourceFiles = (record.sources ?? []).flatMap((glob) =>
        globSync(glob, { cwd: root }).filter((f) => /\.[cm]?tsx?$/.test(f)),
      );
      const roots = [...(record.files ?? []).map((file) => join(node.data.root, file)), ...sourceFiles, VITEST_SETUP];
      for (const file of roots) {
        for (const f of closureFiles(importInputs, file)) {
          const { names, opaque } = scan(f);
          for (const o of opaque)
            problems.push(
              `${f}: reads the capabilities in a form that names none (${o.trim()}); read each as .capabilities.<name>`,
            );
          for (const name of names) (f.startsWith(HARNESS) || file === VITEST_SETUP ? harnessReads : own).add(name);
        }
      }
      const declared = new Set(record.capabilities ?? []);
      const where = `${node.data.root}/project.json runtimeAcceptance ${(record.files ?? []).join(', ')}`;
      for (const name of own)
        if (!declared.has(name)) problems.push(`${where}: reads the capability ${name}; add it to \`capabilities\``);
      for (const name of declared)
        if (!own.has(name))
          problems.push(`${where}: declares the capability ${name}, which its import closure does not read; remove it`);
    }
  }
  for (const name of harnessReads)
    if (!HARNESS_CAPABILITIES.includes(name))
      problems.push(
        `packages/test-support reads the capability ${name}; add it to HARNESS_CAPABILITIES (device-tables.mjs) and re-declare no record`,
      );
  for (const name of HARNESS_CAPABILITIES)
    if (!harnessReads.has(name))
      problems.push(`HARNESS_CAPABILITIES names ${name}, which packages/test-support does not read; remove it`);
}

// A record without `devices` runs on the intersection of the pack devices of its modules (defaultDevices): a note per record that
// loses a device of its project module's own packs, naming the module that lacks it. Not a failure.
const manifests = moduleManifests(root);
const byRoot = new Map([...manifests].map(([id, { root: r, manifest }]) => [r, { id, manifest }]));
const moduleDevices = (id) => (manifests.has(id) ? packDevices(manifests.get(id).manifest) : undefined);
for (const node of Object.values(nodes)) {
  const own = byRoot.get(node.data.root);
  const ownDevices = own ? packDevices(own.manifest) : undefined;
  for (const record of node.data.metadata?.runtimeAcceptance ?? []) {
    if (record.devices !== undefined) continue;
    const { dropped } = defaultDevices(record, ownDevices, own?.id, moduleDevices);
    if (dropped.length)
      console.log(
        `note: ${node.data.root} ${(record.files ?? []).join(', ')}: no ${dropped.map((d) => `${d.device} (${d.module})`).join(', ')} device run, a module it declares does not pack there`,
      );
  }
}

// The importers of a harness group file (config/gate.json `harnessGroups`): a change confined to group files selects none of the importers' device tests, so a module that imports a
// group file from outside its group must be declared (a group in `dependents`, a helper in `consumers`), or the change falls back to today's rules (device-owners.mjs `groupImporters`).
// Here the fall-back is a failure: a group file that always falls back is no group file, and a new importer must be declared before it hides.
const importersOf = HARNESS_GROUPS.some((g) => !g.api) ? trackedImporters(root) : () => [];
for (const group of HARNESS_GROUPS) {
  for (const pattern of group.files) {
    if (!group.api && pattern.includes('*'))
      problems.push(`harness group ${group.name}: ${pattern}: a group that lists importers holds files, not globs`);
    if (!pattern.includes('*') && !existsSync(join(root, pattern)))
      problems.push(`harness group ${group.name}: ${pattern} does not exist`);
    if (pattern.includes('*')) continue;
    const { leaks, undeclared } = groupImporters(pattern, importersOf);
    for (const f of leaks)
      problems.push(
        `harness group ${group.name}: ${pattern} is imported by ${f}, outside any group; add it to \`consumers\` of the group, put it in a group, or take ${pattern} out of the group`,
      );
    for (const f of undeclared)
      problems.push(
        `harness group ${group.name}: ${pattern} is imported by ${f} of group ${harnessGroupName(f)}; name the group in \`dependents\``,
      );
  }
  for (const consumer of group.consumers ?? [])
    if (!group.files.some((f) => importersOf(f).includes(consumer)))
      problems.push(`harness group ${group.name}: consumer ${consumer} imports no file of the group; remove it`);
}

// A consumer a group declares is excused from the group-only change, so its device tests do not run then: the device check of the group must run at least one device test that
// imports it (a device run of the check, or a conformance cell, whose test files import the consumer), so the consumer's family is exercised on real firmware.
const consumerGroups = HARNESS_GROUPS.filter((g) => (g.consumers ?? []).length || g.api);
if (consumerGroups.length) {
  const importInputs = testImportInputs(root);
  const checkNode = Object.values(nodes).find((n) => n.name === 'gate-device-check-basic');
  const testsOf = (dep) => {
    if (/^test-conformance(--|$)/.test(dep.target))
      return globSync('tests/conformance/**/*.device.test.ts', { cwd: root });
    const stem = /^test-device--(.+)--[a-z0-9]+$/.exec(dep.target)?.[1];
    const named = dep.projects.flatMap((name) =>
      name.startsWith('tag:')
        ? Object.keys(nodes).filter((n) => nodes[n].data.tags?.includes(name.slice('tag:'.length)))
        : [name],
    );
    return named.flatMap((name) => {
      const node = nodes[name];
      return (node?.data.metadata?.runtimeAcceptance ?? [])
        .flatMap((rec) => rec.files ?? [])
        .filter(
          (f) =>
            !stem ||
            f.replace(/\.device\.test\.ts$/, '') === stem ||
            f
              .split('/')
              .at(-1)
              .replace(/\.device\.test\.ts$/, '') === stem,
        )
        .map((f) => `${node.data.root}/${f}`);
    });
  };
  for (const group of consumerGroups) {
    const deps = checkNode?.data.targets[group.deviceCheck]?.dependsOn ?? [];
    const reached = new Set(
      deps
        .filter((d) => typeof d === 'object')
        .flatMap((d) => testsOf(d))
        .flatMap((f) => closureFiles(importInputs, f)),
    );
    // An api group's importers are not looked at (device-owners.mjs `groupImporters`): each of its files must be in the closure of a device run of its check.
    const needed = group.api ? group.files.filter((f) => !f.includes('*')) : (group.consumers ?? []);
    for (const consumer of needed)
      if (!reached.has(consumer))
        problems.push(
          `harness group ${group.name}: no device run of ${group.deviceCheck} imports the consumer ${consumer}; add a device run (or a conformance cell) that goes through it`,
        );
  }
}

if (problems.length) {
  console.error(`check-keys: ${problems.length} problem(s) in the cache keys:`);
  for (const p of problems.slice(0, 1e6)) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`check-keys: the keys of ${checked} device-test device runs name the test, its sources and its imports`);
