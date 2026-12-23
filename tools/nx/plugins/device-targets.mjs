// Nx plugin: the device and conformance targets, inferred from the device test records (`metadata.runtimeAcceptance` of a project.json,
// docs/TESTING.md "Device test records"). One node per module.toml carries the module's per-file `test-device--<name>` targets with their per-device
// runs and its `test-conformance*` cells; one node per test-only project carries that project's per-file targets. The shape of the targets is in
// device-tests.mjs, their cache keys in device-test-keys.mjs; the build and pack targets are in modules.mjs.
import { dirname, join } from 'node:path';
import { packDevices, isUploadable, isFixture, modulesUnderTestOf } from '../module-manifests.mjs';
import { records } from '../device-records.mjs';
import {
  checkRecordsCover,
  checkRecordPatchSets,
  checkModuleUnderTestCoverage,
  conformanceDeviceRun,
  conformanceStrips,
  conformanceTarget,
  deviceTargets,
  testOnlyNodes,
} from '../device-tests.mjs';
import { serviceLeaves, serviceIds } from '../device-test-keys.mjs';
import {
  coreModules,
  imageModulesOf,
  manifestFiles,
  manifestsById,
  moduleTestFiles,
  projectFilesOf,
  testOnlyOwners,
} from '../module-index.mjs';
import { primaryDevice } from '../primary-device.mjs';
import { conformancePatchSet } from '../../../tests/conformance/manifests.ts';
import { testImportInputs } from '../ts-imports.mjs';
import { checkTargets, foundationFiles } from '../foundations.mjs';
import { pythonImportInputs } from '../py-imports.mjs';

export const createNodesV2 = [
  '**/{module.toml,project.json}',
  (matched, _opts, ctx) => {
    // Lazy for manifests without device targets (including small plugin fixtures).
    let imports;
    const importInputs = (files) => (imports ??= testImportInputs(ctx.workspaceRoot, { whole: true }))(files);
    // the files more than `fanOutLimit` device tests import: no device run holds them, the checks of the gate do (foundations.mjs)
    let hubs;
    const foundations = () => (hubs ??= foundationFiles(ctx.workspaceRoot, importInputs));
    let py;
    const pythonInputs = (seeds) => (py ??= pythonImportInputs(ctx.workspaceRoot))(seeds);
    const byId = manifestsById(ctx.workspaceRoot, manifestFiles(matched));
    const testOwners = testOnlyOwners(projectFilesOf(ctx.workspaceRoot, matched));
    const { coreBuilds } = coreModules(byId);
    const nodes = [];
    for (const { file: f, manifest: m, doc } of byId.values()) {
      const root = dirname(f);
      const deviceTests = moduleTestFiles(ctx.workspaceRoot, root, testOwners)
        .filter((t) => t.endsWith('.device.test.ts'))
        .toSorted();
      const targets = {};
      const uploadable = isUploadable(m);
      const recs = records(join(ctx.workspaceRoot, root));
      const devices = packDevices(m);
      checkRecordsCover(root, recs, deviceTests);
      checkRecordPatchSets(root, recs);
      checkModuleUnderTestCoverage(root, recs, modulesUnderTestOf(join(ctx.workspaceRoot, root)), byId, m.id);
      if (!isFixture(m) && deviceTests.length)
        Object.assign(
          targets,
          deviceTargets('test-device', root, deviceTests, recs, null, importInputs, pythonInputs, uploadable, {
            moduleId: m.id,
            services: serviceLeaves(byId),
            serviceIds: serviceIds(byId),
            projectDevices: devices,
            ownId: m.id,
            foundations: foundations(),
            moduleDevices: (id) => (byId.has(id) ? packDevices(byId.get(id).manifest) : undefined),
            base: ctx.workspaceRoot,
          }),
        );
      if (uploadable) {
        targets['test-conformance-all-modules'] = conformanceTarget(ctx.workspaceRoot, root, m, f, importInputs, true, {
          shippedServices: [...serviceIds(byId)].filter((id) => !isFixture(byId.get(id).manifest)),
        });
        targets['test-conformance'] = conformanceTarget(ctx.workspaceRoot, root, m, f, importInputs, false, {
          patchSet: conformancePatchSet(doc, f),
          services: serviceLeaves(byId),
          serviceIds: serviceIds(byId),
          shippedServices: [...serviceIds(byId)].filter((id) => !isFixture(byId.get(id).manifest)),
        });
        targets[`test-conformance--${primaryDevice(ctx.workspaceRoot)}`] = conformanceDeviceRun(
          root,
          targets['test-conformance'],
          primaryDevice(ctx.workspaceRoot),
        );
      }
      // the records go to the graph as `metadata.runtimeAcceptance`, the one place the gate, the ledger and the checks read them from
      const metadata = recs.length ? { runtimeAcceptance: recs } : undefined;
      if (Object.keys(targets).length || metadata)
        nodes.push([f, { projects: { [root]: { targets, ...(metadata ? { metadata } : {}) } } }]);
    }
    // the strip tasks of the conformance cells (`workspace:conformance-js`): the workspace project holds them once
    const rootProject = matched.find((f) => f === 'project.json');
    if (rootProject)
      nodes.push([rootProject, { projects: { '.': { targets: conformanceStrips(ctx.workspaceRoot, importInputs) } } }]);
    testOnlyNodes(
      ctx.workspaceRoot,
      testOwners,
      byId,
      coreBuilds,
      importInputs,
      pythonInputs,
      nodes,
      imageModulesOf(ctx.workspaceRoot, byId),
      foundations,
    );
    // the checks of the gate hold the foundations (and the files of the harness groups): a change of one reaches them
    const gate = matched.find((f) => f === 'tools/gate/device-check-basic/project.json');
    if (gate) nodes.push([gate, { projects: { [dirname(gate)]: { targets: checkTargets(foundations()) } } }]);
    return nodes;
  },
];
