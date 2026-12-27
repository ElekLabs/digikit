// Nx plugin: one project per module.toml. Edges: [module].requires plus [[object]].sources paths
// that resolve into another module directory. tools/devtools/nx_graph.py reads them from the graph.
// Targets: pack (build stale objects and pack to dist/modules/<dev>/<leaf>.dkm), pack-aliases (renamed copies named by
// metadata.runtimeAcceptance), test-host and test-dsp (vitest directly, after the packs).
// This file wires the plugin. Build and pack targets are in module-build.mjs; the device and conformance targets are inferred by
// plugins/device-targets.mjs (shape in device-tests.mjs, cache keys in device-test-keys.mjs); the sets both read are in module-index.mjs.
import { existsSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { records, packDevices, isFixture, modulesDeclaring } from './module-manifests.mjs';
import {
  buildObjectsTarget,
  fetchObjectsTarget,
  packTarget,
  packAliasesTarget,
  pageBundleTarget,
  dkmodExportTarget,
  workbenchTsCheckTarget,
} from './module-build.mjs';
import { buildSourcesInput } from './not-build-inputs.mjs';
import {
  coreModules,
  imageModulesOf,
  manifestFiles,
  manifestsById,
  moduleTestFiles,
  packableModules,
  projectFilesOf,
  testOnlyOwners,
} from './module-index.mjs';
import { createNodesV2 as deviceTargets } from './plugins/device-targets.mjs';
import { standaloneRustTests } from './cargo.mjs';
import {
  DEVICE_FACTS,
  DSP_FINGERPRINT,
  allRigConformance,
  deviceFacts,
  dspFingerprint,
  fxWriteConformance,
  moduleRigConformance,
  DSP_CONFORMANCE,
  DSP_CONFORMANCE_ALL_MODULES,
  RIG_KIT_ROOT,
  rigTarget,
} from './rig-tests.mjs';

// What a module's host C tests (packages/test-support/src/c-harness.ts) compile besides the module: the SDK and runtime headers, the port
// bindings, the shared harness of the sample pool, and the helper itself.
const HOST_C_INPUTS = [
  '{workspaceRoot}/packages/test-support/src/c-harness.ts',
  '{workspaceRoot}/sdk/include/**/*',
  '{workspaceRoot}/runtime/core/include/**/*',
  '{workspaceRoot}/ports/bindings/include/**/*',
  '{workspaceRoot}/tests/fixtures/sample-pool-dn2/**/*',
];

export { createDependencies } from './module-dependencies.mjs';

export const createNodesV2 = [
  '**/{module.toml,project.json}',
  (matched, _opts, ctx) => {
    const files = manifestFiles(matched);
    const projectFiles = projectFilesOf(ctx.workspaceRoot, matched);
    const testOwners = testOnlyOwners(projectFiles);
    // id -> manifest, so an alias can find the devices of its source module.
    const byId = manifestsById(ctx.workspaceRoot, files);
    const { coreManifests, coreBuilds } = coreModules(byId);
    const imageModules = imageModulesOf(ctx.workspaceRoot, byId);
    const packable = packableModules(
      byId,
      projectFiles,
      ['effect', 'machine'].flatMap((kind) => modulesDeclaring(ctx.workspaceRoot, kind)),
    );
    const nodes = [...byId.values()].map(({ file: f, manifest: m, objects, doc }) => {
      const root = dirname(f);
      const project = {
        ...buildSourcesInput,
        name: m.id,
        root,
        tags: ['module', `type:${m.type}`],
      };
      if (!isFixture(m) && m.category !== 'core') project.tags.push('release-module');
      // the services release group (nx.json); each carries a surface.toml baseline (tools/nx/service-versions.mjs)
      if (!isFixture(m) && m.role === 'service') project.tags.push('release-service');
      // every core module with a built object: the objects the device tests hold as outputs of `build-objects` (tracked-objects.mjs, category core)
      if (coreBuilds.has(m.id)) project.tags.push('core-objects');
      if (coreBuilds.has(m.id) && imageModules.has(m.id)) project.tags.push('acceptance-image');
      const tests = moduleTestFiles(ctx.workspaceRoot, root, testOwners);
      const hostTests = tests.filter(
        (t) =>
          !t.endsWith('.device.test.ts') &&
          !t.endsWith('.rig.test.ts') &&
          !t.endsWith('.integration.test.ts') &&
          !t.endsWith('.hostc.test.ts'),
      );
      // host tests that compile the module's C with `cc` (vitest.host/module-host-c.json): level integration, a 300 s hang guard
      const hostCTests = tests.filter((t) => t.endsWith('.hostc.test.ts'));
      const rigTests = tests.filter((t) => t.endsWith('.rig.test.ts'));
      const shipped = !isFixture(m);
      const targets = {};
      const recs = records(join(ctx.workspaceRoot, root));
      const devices = packDevices(m);
      if (coreBuilds.has(m.id))
        targets['build-objects'] = buildObjectsTarget(
          ctx.workspaceRoot,
          byId,
          m,
          root,
          objects,
          coreBuilds,
          coreManifests,
        );
      if (coreBuilds.has(m.id)) targets['fetch-objects'] = fetchObjectsTarget(root, objects);
      if (devices.length && packable.has(m.id))
        targets.pack = packTarget(ctx.workspaceRoot, byId, m, devices, coreBuilds.has(m.id), coreBuilds);
      // The merge gate's static checks run `lint`: it carries the generated-file check of a module with a Workbench declaration.
      const hasQueries =
        existsSync(join(ctx.workspaceRoot, root, 'workbench')) &&
        readdirSync(join(ctx.workspaceRoot, root, 'workbench')).some((f) => f.endsWith('.proto'));
      // The lint dependencies of the module's own checks: `lint` of a module with a page builds its page bundle (the bundle command fails
      // when two builds differ). The generated-file check of a Workbench declaration (workbench-ts-check) needs the patchkit build, so it is
      // level integration (tools/nx/test-levels.mjs) and a merge gate target, not a lint dependency.
      const lintDeps = [];
      if (
        existsSync(join(ctx.workspaceRoot, root, 'workbench.toml')) ||
        hasQueries ||
        existsSync(join(ctx.workspaceRoot, root, 'generators'))
      ) {
        targets['workbench-ts-check'] = workbenchTsCheckTarget(root);
      }
      const hasPage = existsSync(join(ctx.workspaceRoot, root, 'workbench/index.tsx'));
      if (hasPage) {
        targets['page-bundle'] = pageBundleTarget(root, m.id);
        lintDeps.push('page-bundle');
      }
      // The runtime is the SDK release, not a module an author exports: it states no version of its own (`[runtime] version` of sdk/decl), so it has no .dkmod.
      if (m.role !== 'runtime') targets['dkmod-export'] = dkmodExportTarget(m.id, hasPage, m.version);
      if (lintDeps.length) {
        // Nx lets the project's own `lint` replace a target of this plugin, so such a lint must list the checks itself.
        const own = projectFiles.find(([f]) => dirname(f) === root)?.[1].targets?.lint;
        if (!own) targets.lint = { executor: 'nx:noop', cache: false, dependsOn: lintDeps };
        else
          for (const dep of lintDeps)
            if (!own.dependsOn?.includes(dep))
              throw new Error(
                `${root}/project.json: its lint target must list ${dep} in dependsOn (the module has workbench/index.tsx)`,
              );
      }
      const aliasesTarget = packAliasesTarget(ctx.workspaceRoot, byId, recs);
      if (aliasesTarget) targets['pack-aliases'] = aliasesTarget;
      if (shipped && hostTests.length)
        targets['test-host'] = {
          executor: 'nx:run-commands',
          cache: false,
          inputs: [
            'hostTests',
            '{workspaceRoot}/vitest.host/module-tests.json',
            '{workspaceRoot}/vitest.host/module-pages.json',
            ...HOST_C_INPUTS,
          ],
          outputs: [],
          options: {
            command: `pnpm exec vitest run --config vitest.host.config.ts --project module-tests --project module-pages ${root}/`,
            cwd: '.',
          },
        };
      if (shipped && hostCTests.length)
        targets['test-host-c'] = {
          executor: 'nx:run-commands',
          cache: false,
          inputs: ['hostCIntegration', '{workspaceRoot}/vitest.host/module-host-c.json'],
          // a core module's object is not committed: fetch-objects reads it from the objects store (a test never builds; CI has no toolchain)
          ...(coreBuilds.has(m.id) ? { dependsOn: ['fetch-objects'] } : {}),
          outputs: [],
          options: {
            command: `pnpm exec vitest run --config vitest.host.config.ts --project module-host-c ${root}/`,
            cwd: '.',
          },
        };
      // standalone Rust host tests of the module crate
      const rustTests = standaloneRustTests(ctx.workspaceRoot, root);
      if (rustTests) {
        targets['rust-tests'] = rustTests;
        project.tags.push('rust-cached');
      }
      // sound checks on the SHARC-only rig (packages/sharc-rig-kit, docs/TESTING.md "Sound checks"): tests/rig/*.toml run by tests/*.rig.test.ts
      const rig = moduleRigConformance(ctx.workspaceRoot, f, doc);
      if (rigTests.length) targets['test-dsp'] = rigTarget(ctx.workspaceRoot, root, rig?.soundInputs, m.id);
      if (rig) targets[DSP_CONFORMANCE] = rig.target;
      if (Object.keys(targets).length) project.targets = targets;
      return [f, { projects: { [root]: project } }];
    });
    const rigProjectFile = `${RIG_KIT_ROOT}/project.json`;
    if (matched.includes(rigProjectFile))
      nodes.push([
        rigProjectFile,
        {
          projects: {
            [RIG_KIT_ROOT]: {
              targets: {
                [DSP_CONFORMANCE_ALL_MODULES]: allRigConformance(),
                [DSP_CONFORMANCE]: fxWriteConformance(),
                [DSP_FINGERPRINT]: dspFingerprint(),
                [DEVICE_FACTS]: deviceFacts(),
              },
            },
          },
        },
      ]);
    // Every project that a build can list defines `buildSources` (not-build-inputs.mjs).
    for (const [f] of projectFiles) nodes.push([f, { projects: { [dirname(f)]: { ...buildSourcesInput } } }]);
    // The device and conformance nodes of plugins/device-targets.mjs: one registration in nx.json (a new entry there would change the global hash of every task).
    return [...nodes, ...deviceTargets[1](matched, _opts, ctx)];
  },
];
