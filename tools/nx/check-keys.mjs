// Check (the `device-keys` target of the workspace project, which `lint` depends on): the cache key of every device-test device run names the files the
// test reads, so an edit of one of them cannot leave a cached result in place.
// On the resolved project graph (`nx graph`), for each `test-device--<file>--<device>` target:
//  - the test file itself is an input;
//  - each path its runtimeAcceptance record lists in `sources` is an input (as written, or covered by a glob of the key; a driver package
//    file counts only when it holds device facts, like the imports below);
//  - each file in the relative-import closure of the test file is an input, except the driver packages that only the full key holds
//    (`withoutDriver` in tools/nx/device-test-keys.mjs; the files that hold device facts stay).
// Every `dependentTasksOutputFiles` pattern in the inputs of a device-test target (a device run, the no-op parent, a conformance cell) matches an output
// a task of its dependency closure declares: Nx hashes nothing for a pattern that matches no output, so a mistyped glob leaves the key silently without the bytes.
// It also checks that the devices a runtimeAcceptance record declares are the ones the test source pins, and that the test-source exclusions of nx.json and of the `moduleUnderTestFiles` input of a module are the ones the rule derives.
// The closure here is read with a plain regular expression, not with `tools/nx/ts-imports.mjs` that builds the key, so a fault of that
// reader shows. Run it through its Nx task (`pnpm nx:pilot run workspace:device-keys`): that is the supported entry point; it reads the graph the Nx run cached (tools/nx/project-graph.mjs).
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, matchesGlob, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readTaskGraph } from './project-graph.mjs';
import { moduleUnderTestFilesInput, MODULE_UNDER_TEST_FILES, withoutDriver } from './device-test-keys.mjs';
import { DEVICES } from './device-owners.mjs';
import { pinned } from './device-pins.mjs';
import { defaultDevices, recordDevices } from './device-tests.mjs';
import { moduleManifests, packDevices } from './module-manifests.mjs';
import { notBuildFiles } from './not-build-inputs.mjs';
import { testSourceGlobs } from './test-source.mjs';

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

// The tasks `project:target` reaches through `dependsOn`, itself excluded (a project name may hold `:` only before the target, so the last `:` splits).
const projectNames = Object.keys(nodes);
const dependencyTasks = (name, target) => {
  const seen = new Set();
  const visit = (project, tgt) => {
    const entries = nodes[project]?.data.targets?.[tgt]?.dependsOn ?? [];
    for (const entry of entries) {
      const spec = typeof entry === 'string' ? { target: entry } : entry;
      let [dep, depTarget] = [undefined, spec.target];
      if (depTarget.startsWith('^')) [depTarget, dep] = [depTarget.slice(1), 'dependencies'];
      else if (depTarget.includes(':')) {
        const at = depTarget.lastIndexOf(':');
        [dep, depTarget] = [[depTarget.slice(0, at)], depTarget.slice(at + 1)];
      }
      const projects = spec.projects ?? (spec.dependencies ? 'dependencies' : (dep ?? 'self'));
      const named = (Array.isArray(projects) ? projects : [projects]).flatMap((p) =>
        p === 'self'
          ? [project]
          : p === 'dependencies'
            ? (dependencies[project] ?? []).map((d) => d.target)
            : p.startsWith('tag:')
              ? projectNames.filter((n) => nodes[n].data.tags?.includes(p.slice(4)))
              : p.includes('*')
                ? projectNames.filter((n) => matchesGlob(n, p))
                : [p],
      );
      for (const next of named) {
        const id = `${next}:${depTarget}`;
        if (seen.has(id) || !nodes[next]?.data.targets?.[depTarget]) continue;
        seen.add(id);
        visit(next, depTarget);
      }
    }
  };
  visit(name, target);
  return [...seen].map((id) => {
    const at = id.lastIndexOf(':');
    return nodes[id.slice(0, at)].data.targets[id.slice(at + 1)].outputs ?? [];
  });
};
// Two path globs that can name one file: segment by segment, `**` takes any rest, an output that is a directory holds everything below it.
const overlap = (a, b) => {
  const [x, y] = [a.split('/'), b.split('/')];
  const go = (i, j) => {
    if (x[i] === '**' || y[j] === '**') return true;
    if (j === y.length) return true;
    if (i === x.length) return false;
    return (matchesGlob(x[i], y[j]) || matchesGlob(y[j], x[i])) && go(i + 1, j + 1);
  };
  return go(0, 0);
};
const outputGlobs = (outputs, project) =>
  outputs.map((o) =>
    o.replace(WS, '').replace('{projectRoot}', project.data.root).replace('{projectName}', project.name),
  );
for (const [name, node] of Object.entries(nodes)) {
  for (const [target, config] of Object.entries(node.data.targets ?? {})) {
    if (!/^test-(device|conformance)/.test(target) || config.executor === 'nx:noop') continue;
    const patterns = (config.inputs ?? [])
      .map((i) => i?.dependentTasksOutputFiles)
      .filter((p) => typeof p === 'string');
    if (!patterns.length) continue;
    const declared = dependencyTasks(name, target).flatMap((outputs) => outputGlobs(outputs, node));
    for (const pattern of new Set(patterns))
      if (!declared.some((o) => overlap(pattern, o)))
        problems.push(`${name}:${target}: no task it depends on declares an output that matches ${pattern}`);
  }
}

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

if (problems.length) {
  console.error(`check-keys: ${problems.length} problem(s) in the cache keys:`);
  for (const p of problems.slice(0, 1e6)) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`check-keys: the keys of ${checked} device-test device runs name the test, its sources and its imports`);
