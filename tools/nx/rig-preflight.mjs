// Rig preflight: the device-run failures that are knowable without booting (docs/TESTING.md "Rig preflight"). For each device run it
// resolves the rig with the pure rules (image source, patchkit runner), then checks that every artifact the device run's record declares
// (the DIGI_DECLARED_ARTIFACTS list, the one the undeclared-artifact guard uses) exists or is built by a dependency of the device run.
// Reads device data and the Nx graph only; never a device name.
//   node tools/nx/rig-preflight.mjs <project>:test-device[--<file>]--<dev> ...   named device runs (a no-op parent expands to its device runs)
//   node tools/nx/rig-preflight.mjs --all                                      every device run in the graph
import { globSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { cellShorts } from './device-files.mjs';

const WS = '{workspaceRoot}/';
// a device run: `test-device--<file>--<dev>`, or `test-device--<dev>` for a project with one device test file
const DEVICE_RUN = /^test-device--(?:.+--)?[a-z0-9]+$/;

/**
 * The rig rule, in one place (mirror of tests/regression/runtime/rig/image.ts `resolveImage` over `rigPlan`, whose prebuilt-image test is
 * a device with an `[acceptance]` cell, `cellShorts` of device-files.mjs): a device without prebuilt images builds its image at test time and needs the
 * patchkit runner (the rig throws "needs patchExec"). `cells`: the devices with an acceptance cell.
 */
export const rigNeeds = (device, cells) => ({ patchExec: !cells.has(device) });

// The `{ project, target }` tasks a dependsOn entry names (a string `project:target`, a bare `target` of the own project, or `{ target, projects }`).
const tasksOf = (entry, own, tags = new Map()) => {
  if (typeof entry === 'string') {
    const at = entry.indexOf(':');
    return [at < 0 ? { project: own, target: entry } : { project: entry.slice(0, at), target: entry.slice(at + 1) }];
  }
  if (!entry?.target || entry.dependencies) return [];
  const projects = Array.isArray(entry.projects) ? entry.projects : entry.projects ? [entry.projects] : [own];
  return projects
    .flatMap((project) => (project.startsWith?.('tag:') ? (tags.get(project.slice('tag:'.length)) ?? []) : [project]))
    .map((project) => ({ project: project === 'self' ? own : project, target: entry.target }));
};

/** The device runs under `ids` (`project:target`): a device run is itself, a no-op parent expands to its dependencies. `missing`
 * collects the targets a no-op parent names that do not exist (Nx skips such a dependency without a word). */
export const expandDeviceRuns = (ids, configs, missing = []) => {
  const out = new Set();
  const visit = (id, depth, parent) => {
    const at = id.indexOf(':');
    const project = id.slice(0, at);
    const target = id.slice(at + 1);
    const config = configs.get(project)?.[target];
    if (!config) {
      if (parent) missing.push({ parent, id });
      return;
    }
    if (DEVICE_RUN.test(target) && config.options?.env?.DIGI_DEVICE) out.add(id);
    else if (config.executor === 'nx:noop' && depth < 3)
      for (const dep of config.dependsOn ?? [])
        for (const t of tasksOf(dep, project, configs.tags)) visit(`${t.project}:${t.target}`, depth + 1, id);
  };
  for (const id of ids) visit(id, 0);
  return [...out];
};

const outputsOf = (id, configs) => {
  const at = id.indexOf(':');
  return (configs.get(id.slice(0, at))?.[id.slice(at + 1)]?.outputs ?? []).map((o) => o.replace(WS, ''));
};

/**
 * The problems of one device run, as `{ file, deviceRun, problem, fix }`.
 * `configs`: project name -> its target configs (the graph's `data.targets`). `facts`: `cells` (devices with an acceptance cell) and
 * `exists(glob)` (a file of the workspace matches), `modules under test` (project name -> the module ids it names as modules under test).
 */
export const deviceRunProblems = (id, configs, facts) => {
  const at = id.indexOf(':');
  const project = id.slice(0, at);
  const config = configs.get(project)?.[id.slice(at + 1)];
  const env = config?.options?.env ?? {};
  const device = env.DIGI_DEVICE;
  const file =
    (config?.options?.command?.match(/\S+\.device\.test\.ts/g) ?? []).at(-1)?.replace(/^(\.\.\/)+/, '') ?? id;
  const found = [];
  const add = (problem, fix) => found.push({ file, deviceRun: id, problem, fix });
  if (!device) return found;
  const deps = (config.dependsOn ?? []).flatMap((d) => tasksOf(d, project)).map((t) => `${t.project}:${t.target}`);
  const built = deps.flatMap((d) => outputsOf(d, configs));
  const buildsPackOf = (leaf) =>
    built.some((o) => o === `dist/modules/${device}/${leaf}.dkm` || o === `dist/modules/${device}/${leaf}.dks`);
  const buildsDir = (dir) => built.some((o) => o === dir || o.startsWith(`${dir}/`));

  if (rigNeeds(device, facts.cells).patchExec) {
    if (env.DIGI_PATCHKIT_LIVE !== '1')
      add(
        `${device} has no prebuilt images and the device run has no patchkit runner (the rig throws "needs patchExec")`,
        `import tests/regression/runtime/patchkit.ts in the test (it marks the device run live) or take ${device} off the record's devices`,
      );
    if (!deps.includes('patchkit:cli') || !built.includes('dist/patchkit/patchkit'))
      add(
        `${device} needs patchkit at run time and the device run does not depend on the patchkit build`,
        'add patchkit:cli to the device run dependsOn',
      );
  }

  const declared = env.DIGI_DECLARED_ARTIFACTS;
  if (declared && declared !== '*') {
    for (const item of declared.split(',').filter(Boolean)) {
      if (item.startsWith('pack:')) {
        const leaf = item.slice('pack:'.length);
        const packDeps = deps.filter(
          (d) => d.endsWith(':pack') && d.slice(0, -':pack'.length).split('/').at(-1) === leaf,
        );
        // a module under test's pack is allowed in the key, not loaded by every test: only a pack the device run depends on, or no module under test names, must exist
        const moduleUnderTestOnly =
          !packDeps.length && (facts.modulesUnderTest?.get(project) ?? []).some((id) => id.split('/').at(-1) === leaf);
        if (!moduleUnderTestOnly && !buildsPackOf(leaf) && !facts.exists(`dist/modules/${device}/${leaf}.dk[ms]`))
          add(
            `declared pack ${leaf} for ${device} is not in dist/modules/${device} and no dependency builds it`,
            `the module does not pack for ${device} (check its ports) or the record lists it for a device it does not run on; else add its :pack dependency`,
          );
      } else if (item === 'port' || item === 'port-test') {
        const dir = item === 'port' ? 'dist/ports' : 'dist/ports-test';
        if (!buildsDir(dir) && !facts.exists(`${dir}/${device}-*.dkport`))
          add(
            `declared ${item} files for ${device} are missing and no dependency builds them`,
            `add patchkit:${item === 'port' ? 'ports' : 'ports-test'} to dependsOn`,
          );
      }
    }
  }
  return found;
};

/** The preflight of `ids` over the graph configs: `{ deviceRuns, problems }`. */
export const preflight = (ids, configs, facts) => {
  const missing = [];
  const deviceRuns = expandDeviceRuns(ids, configs, missing);
  const named = missing.map(({ parent, id }) => ({
    file: parent,
    deviceRun: id,
    problem: 'named by a no-op parent but no such target exists, so Nx skips it',
    fix: 'rename it to the current target (one key per device test file: test-device--<file>--<dev>) or drop it',
  }));
  return { deviceRuns, problems: [...named, ...deviceRuns.flatMap((id) => deviceRunProblems(id, configs, facts))] };
};

export const problemLine = (p) => `${p.file}: ${p.deviceRun}: ${p.problem} — ${p.fix}`;

/** Facts from the workspace: device data and the files under `root`. */
export const workspaceFacts = (root, projects = []) => ({
  modulesUnderTest: new Map(projects.map((p) => [p.name, p.modulesUnderTest ?? []])),
  cells: new Set(cellShorts(root)),
  exists: (glob) => globSync(glob, { cwd: root }).length > 0,
});

/** Config map from `loadProjects` rows (`{ name, config }`). */
// The tag of a project names it in a `projects: ['tag:x']` of a dependsOn entry (the Nx selector): the map carries `tags`, tag -> project names.
export const configsOf = (projects) => {
  const tags = new Map();
  for (const p of projects) for (const t of p.tags ?? []) tags.set(t, [...(tags.get(t) ?? []), p.name]);
  return Object.assign(new Map(projects.map((p) => [p.name, p.config ?? {}])), { tags });
};

/** Every device run in the graph. */
export const allDeviceRuns = (configs) =>
  [...configs].flatMap(([project, targets]) =>
    Object.keys(targets)
      .filter((t) => DEVICE_RUN.test(t) && targets[t].options?.env?.DIGI_DEVICE)
      .map((t) => `${project}:${t}`),
  );

const main = async () => {
  const { loadProjects } = await import('./test-subset.mjs');
  const root = resolve(fileURLToPath(import.meta.url), '../../..');
  const args = process.argv.slice(2);
  if (!args.length || args.some((a) => a.startsWith('-') && a !== '--all')) {
    console.error('usage: node tools/nx/rig-preflight.mjs --all | <project>:test-device[--<file>]--<dev> ...');
    process.exit(2);
  }
  const projects = loadProjects(root);
  const configs = configsOf(projects);
  // --all also checks the basic device check's names (tools/gate/device-check-basic)
  const ids = args.includes('--all') ? [...allDeviceRuns(configs), 'gate-device-check-basic:device'] : args;
  const { deviceRuns, problems } = preflight(ids, configs, workspaceFacts(root, projects));
  if (!deviceRuns.length) {
    console.error(`rig-preflight: no device run in ${ids.join(' ')}`);
    process.exit(2);
  }
  for (const p of problems) console.log(problemLine(p));
  console.log(`rig-preflight: ${deviceRuns.length} device runs, ${problems.length} problems`);
  process.exit(problems.length ? 1 : 0);
};

// not a top-level await: test-subset.mjs imports this file
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) void main();
