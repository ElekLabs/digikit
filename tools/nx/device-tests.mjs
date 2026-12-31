// The shape of device-test targets: dependsOn, command and env, the dt2/dn2 device runs and the per-file targets, and the
// conformance, test-only and regression nodes. The cache keys are in device-test-keys.mjs; build and pack targets are in module-build.mjs.
import { globSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { cellShorts, deviceShortsWhere, noDspShorts, patchSetNames } from './device-files.mjs';
import { deviceImagesTarget } from './device-image-targets.mjs';
import { CONFORMANCE_DIR } from './device-owners.mjs';
import { checkPatchSets, patchSetsOf } from './device-tables.mjs';
import { EMULATOR_DSP_MODES, isEmulatorDsp } from '../../packages/test-support/src/emulator/dsp-mode.ts';
import { buildKeyInputs, guardRuns } from './build-guard.mjs';
import { packAliasesTarget } from './module-build.mjs';
import { isProverFile, proverRuns } from './foundations.mjs';
import { isUploadable, manifestClosure, packDevices, read, records } from './module-manifests.mjs';
import {
  declaredArtifacts,
  serviceIds,
  deviceInputs,
  forDevice,
  serviceLeaves,
  moduleUnderTestFilesInput,
  stripOutput,
  stripTarget,
} from './device-test-keys.mjs';

export const IMAGE_BUILD = { target: 'build-objects', projects: ['tag:acceptance-image'] };

// every committed core object, built (checked) first: the full key holds them as outputs of these tasks
export const CORE_OBJECTS = { target: 'build-objects', projects: ['tag:core-objects'] };
// Writes the hash of the image, plan and address map that `patchkit apply` makes for each acceptance firmware and patch set
// (tools/nx/device-images.mjs), for every device: `patchkit:device-images` merges the per-device targets. A run on one device depends on the
// target of that device alone (`imagesOf`), so an image of another device is not built for it.
export const DEVICE_IMAGES = 'patchkit:device-images';
export const imagesOf = (device) => `patchkit:${deviceImagesTarget(device)}`;
// Writes the digest of each device file but its patch sets (tools/nx/device-profiles.mjs): a narrow key holds all of them, and no image.
export const DEVICE_PROFILES = 'patchkit:device-profiles';
// Writes the `needs` verdict of the packs in tests/regression/runtime/needs-packs.json (tools/nx/pack-verdicts.mjs).
export const PACK_VERDICTS = 'patchkit:pack-verdicts';
// The system package every harness card carries (tests/regression/runtime/system-package.ts).
export const SYSTEM_PACKAGE = 'core/runtime:package';
// Shared device dependencies before splitting by device. A no-SHARC device run substitutes its own daemon.
const DAEMONS = 'digi-control:daemons';
export const SHARED_TASKS = ['patchkit:cli', DAEMONS];
// The daemon of the devices without a SHARC DSP (digi-control `daemon-nodsp`, dist/bin/digi-emud-nodsp).
export const DAEMON_NODSP = 'digi-control:daemon-nodsp';
const NO_DSP = noDspShorts();
// Device and conformance tasks run behind this wrapper: it takes one machine-wide emulator slot. It only schedules and is
// no input: it cannot change a result, and Nx does not cache failures.
export const EMU_SLOT = 'node tools/devtools/emu-slot.mjs --';

// The DSP mode of a run target: coupled when a record that lists one of its files says `"dsp": "sharc"`; no field is zero, and so is `"link"` (the DSP link
// responder runs no DSP, so the task takes the cores of a zero one). emu-slot.mjs takes the cores of the task from it (DIGI_EMU_DSP). A test that needs the DSP
// and runs in a zero or link record fails in `resolveDsp` (packages/test-support/src/device/session.ts).
export const taskMode = (tests, recs) => {
  for (const rec of recs)
    if (rec.dsp !== undefined && !isEmulatorDsp(rec.dsp))
      throw new Error(
        `metadata.runtimeAcceptance: dsp ${JSON.stringify(rec.dsp)} is not ${EMULATOR_DSP_MODES.join(', ')}`,
      );
  return recs.some((rec) => rec.dsp === 'sharc' && (rec.files ?? []).some((f) => tests.includes(f))) ? 'sharc' : 'zero';
};

// `opts`: see deviceInputs (device-test-keys.mjs).
export const deviceTarget = (...args) => deviceParts(...args).target;
// The run target and the strip task its key follows (`stripTarget`): none when the key holds no stripped TypeScript.
export const deviceParts = (
  root,
  tests,
  recs,
  imageInput,
  importInputs,
  pythonInputs,
  uploadable = false,
  opts = {},
) => {
  const dependsOn = [
    ...SHARED_TASKS,
    IMAGE_BUILD,
    CORE_OBJECTS,
    DEVICE_IMAGES,
    DEVICE_PROFILES,
    PACK_VERDICTS,
    SYSTEM_PACKAGE,
  ];
  if (uploadable) dependsOn.push('pack');
  // a module under test that goes on the card as a pack: its pack is in the key (`packOutputs`), so the task builds it first
  for (const id of opts.modulesUnderTest ?? []) if (opts.moduleUnderTestRoots?.[id]?.pack) dependsOn.push(`${id}:pack`);
  for (const rec of recs) {
    for (const id of rec.modules ?? []) {
      dependsOn.push(`${id}:pack`);
      // a service: the port file that goes on the card with it; the test fixture service takes the port file of the test image (it lists the fixture's hook, which a
      // production port file does not)
      // a test that loads a service may read both port files (its declared artifacts hold `port` and `port-test`), so both are built first
      if (opts.serviceIds?.has(id)) {
        for (const portTask of ['patchkit:ports', 'patchkit:ports-test'])
          if (!dependsOn.includes(portTask)) dependsOn.push(portTask);
      }
    }
    if (Object.keys(rec.aliases ?? {}).length) dependsOn.push('pack-aliases');
    if (rec.plusdrive) dependsOn.push('plusdrive-format:cli');
    if (rec.oldestCoreImage) dependsOn.push('workspace:oldest-core-image');
    if (rec.dksampleWasm) dependsOn.push('dksample:wasm');
    if (rec.dkprofWasm) dependsOn.push('dkprof:wasm');
  }
  const { inputs, patchkitLive, patchkitToolsLive, patchkitWasm, needsPlusdrive, stripped } = deviceInputs(
    root,
    tests,
    recs,
    imageInput,
    importInputs,
    pythonInputs,
    uploadable,
    opts,
  );
  if (stripped.length && opts.stripName) dependsOn.push(opts.stripName);
  if (needsPlusdrive) dependsOn.push('plusdrive-format:cli'); // the cards the test builds are keyed on the plusdrive binary
  if (patchkitToolsLive) dependsOn.push('patchkit-tools:cli'); // the test runs `patchkit-tools store dump`
  if (patchkitWasm) dependsOn.push('patchkit:wasm'); // patchkit.wasm: the test runs `wb transfer`, installs modules, or decodes the header of a declared pack
  const target = {
    executor: 'nx:run-commands',
    cache: true,
    inputs,
    dependsOn: [...new Set(dependsOn)],
    outputs: [],
    options: {
      command: `${EMU_SLOT} pnpm --filter @digi/regression test:runtime ${tests.map((t) => `../../${root}/${t}`).join(' ')}`,
      cwd: '.',
      // a full key holds the patchkit binary, a live closure the patchkit key: runtime/patchkit-exec.ts runs patchkit only then
      env: {
        DIGI_PATCHKIT_LIVE: patchkitLive ? '1' : '',
        DIGI_PATCHKIT_TOOLS_LIVE: patchkitToolsLive ? '1' : '',
        // the DSP mode of the files (the records' `dsp`): emu-slot.mjs takes the cores of the task from it
        DIGI_EMU_DSP: taskMode(tests, recs),
        // the packs and port files the key holds (`*`: all of them): the readers of dist/ artifacts throw on any other (declared-artifacts.ts)
        DIGI_DECLARED_ARTIFACTS: declaredArtifacts(recs, uploadable, { ...opts, wasm: patchkitWasm }),
        // the patch sets the key holds (`*`: all of them): booting or reading another throws (declared-patch-sets.ts)
        DIGI_DECLARED_PATCH_SETS: declaredPatchSets(recs, opts, patchkitLive),
        DIGI_RECORD_PATCH_SETS: recordPatchSets(recs),
        DIGI_DECLARED_RECORD: `the runtimeAcceptance record of ${root}/project.json for ${tests.join(', ')}`,
      },
    },
  };
  return { target, strip: stripped.length && opts.stripName ? stripTarget(stripped, opts.stripOut) : undefined };
};

// The `declared` artifacts (`pack:<leaf>`, ...) of a device run without the packs of the modules that do not pack for `device` (`opts.moduleDevices`): the records of a
// project that run on different devices share its modules under test, and the run of a device its module lacks a port for never loads that module.
const packableOn = (device, declared, recs, opts) => {
  const ids = [opts.moduleId, ...(opts.modulesUnderTest ?? []), ...recs.flatMap((rec) => rec.modules ?? [])].filter(
    Boolean,
  );
  const leafOf = (id) => id.split('/').at(-1);
  const packsHere = (leaf) => {
    const lists = ids.filter((id) => leafOf(id) === leaf).map((id) => opts.moduleDevices?.(id));
    return lists.every((list) => !list) || lists.some((list) => list?.includes(device));
  };
  return declared
    .split(',')
    .filter((item) => !item.startsWith('pack:') || packsHere(item.slice('pack:'.length)))
    .join(',');
};

// One cached target per test file, so an edit or a failure in one file reruns only that file.
// `name` stays the target everything selects: a no-op parent of the per-file targets.
// Each run target is split in device runs, `<name>--dt2` and `<name>--dn2` (env DIGI_DEVICE), so they run in
// parallel. A file gets only the device runs of the devices it runs on (`fileDevices`): a device run of another device would queue for
// an emulator slot and run nothing. `<name>` stays as a no-op parent with the inputs of the run target.
const coverageDir = (root, deviceRun) => `dist/coverage/${root}/${deviceRun}`;
// A run starts with its coverage directory empty: the raw files of a test that was removed or renamed since the last run of the task never stay in it.
// Recording is a property of device runs only: `mise run tia:record` sets DIGI_GATE_COVERAGE, and only the command of a device task turns it into DIGI_COVERAGE (host tasks never see it).
const COVERAGE_PREFIX = 'export DIGI_COVERAGE="${DIGI_GATE_COVERAGE:-$DIGI_COVERAGE}" && ';
const cleanCoverage = (dir, command) => `rm -rf ${dir} && ${COVERAGE_PREFIX}${command}`;

export const deviceTargets = (
  name,
  root,
  tests,
  recs,
  imageInput,
  importInputs,
  pythonInputs,
  uploadable = false,
  opts = {},
) => {
  const { targets, strip } = fileTargets(
    name,
    root,
    tests,
    recs,
    imageInput,
    importInputs,
    pythonInputs,
    uploadable,
    opts,
  );
  const devicesOf = (key) => {
    // a run target of one file: the file is the last path in its command
    const files = [...(targets[key].options.command.match(/\S+\.device\.test\.ts/g) ?? [])].map((f) =>
      f.slice(`../../${root}/`.length),
    );
    return unionDevices(
      files.map((file) => fileDevices(file, recs, opts.projectDevices, undefined, opts.ownId, opts.moduleDevices)),
    );
  };
  const split = {};
  for (const [key, target] of Object.entries(targets)) {
    if (!target.options?.command) {
      // a parent of file targets stands for the device runs of all of them
      const runs = [
        ...new Set(
          (target.dependsOn ?? []).flatMap((child) => (targets[child]?.options?.command ? devicesOf(child) : [])),
        ),
      ];
      split[key] = target.inputs ? { ...target, inputs: forDevice(target.inputs, null, runs) } : target;
      continue;
    }
    const devices = devicesOf(key);
    const deviceRuns = devices.map((device) => `${key}--${device}`);
    split[key] = { executor: 'nx:noop', inputs: forDevice(target.inputs, null, devices), dependsOn: deviceRuns };
    devices.forEach((device, i) => {
      split[deviceRuns[i]] = {
        ...target,
        // a device outside the acceptance devices has no daemon key, image hashes or patchkit key in dist/bytes, so a cached result could not follow its inputs
        ...(ALL_DEVICES.includes(device) ? {} : { cache: false }),
        dependsOn: target.dependsOn.flatMap((task) => {
          // a device without a SHARC DSP has no entry in dist/daemons.json: its daemon is the build without a core
          if (task === DAEMONS && NO_DSP.includes(device)) return [DAEMON_NODSP];
          // the images of its own device; a device without a cell has none (no [acceptance] firmware to patch)
          if (task === DEVICE_IMAGES) return cellShorts().includes(device) ? [imagesOf(device)] : [];
          return [task];
        }),
        inputs: [
          ...forDevice(target.inputs, device),
          // the guard set follows the build of the daemon; every other device run leaves it out (tools/nx/build-guard.mjs)
          ...(opts.buildGuard?.(deviceRuns[i]) ? buildKeyInputs(device) : []),
          { env: 'DIGI_DEVICE' },
        ],
        // coverage profiles (DIGI_COVERAGE=1) of this device run: written to, and restored from, the cache entry of the task
        outputs: [`{workspaceRoot}/${coverageDir(root, deviceRuns[i])}`],
        options: {
          ...target.options,
          command: cleanCoverage(coverageDir(root, deviceRuns[i]), target.options.command),
          env: {
            ...target.options.env,
            // a pack of a module that has no pack for this device cannot be on its card
            DIGI_DECLARED_ARTIFACTS: packableOn(device, target.options.env.DIGI_DECLARED_ARTIFACTS, recs, opts),
            DIGI_DEVICE: device,
            DIGI_COVERAGE_OUT: coverageDir(root, deviceRuns[i]),
          },
        },
      };
    });
  }
  return { ...split, ...strip };
};

// What a file without `devices` runs on: the devices with a ready snapshot. A device that boots cold (`st`) is named by the file.
// Throws when a device test file is in no `metadata.runtimeAcceptance` record of its project: the gate selects, keys and
// places a test by its record. `recs`: the records of project `root`; `deviceTests`: its device test files relative to the root.
// Throws when a record's `patchSets` names a set no device file has (a removed set a record still declares) or is malformed.
export const checkRecordPatchSets = (root, recs, known = patchSetNames()) =>
  recs.forEach((rec) =>
    checkPatchSets(rec, known, `${root}/project.json runtimeAcceptance ${rec.files?.join(', ') ?? ''}`),
  );

// The patch sets a task may boot or read, for the guard of packages/test-support/src/rig/declared-patch-sets.ts (DIGI_DECLARED_PATCH_SETS): the union of
// the `patchSets` of the records of the file (default emulator), or `*` for a key that holds every set: not narrow, or patchkit-live (its key
// holds the patchkit source, which every set's patch reads). Keep in step with `deviceInputs`.
export const declaredPatchSets = (recs, opts = {}, patchkitLive = false) =>
  opts.narrow && !patchkitLive ? recordPatchSets(recs) : '*';

// The sets the records name (default emulator), whatever the key holds: the boot choice of `patchSetOf`, which a `*` guard must not decide.
export const recordPatchSets = (recs) => [...new Set(recs.flatMap(patchSetsOf))].toSorted().join(',');

export const checkRecordsCover = (root, recs, deviceTests) => {
  const listed = new Set(recs.flatMap((rec) => rec.files ?? []));
  const missing = deviceTests.filter((t) => !listed.has(t));
  if (missing.length)
    throw new Error(`metadata.runtimeAcceptance of ${root} has no record for the device tests: ${missing.join(', ')}`);
};

// Throws when a record loads a real service or module (not a fixture) that the project neither names as a module under test nor lists
// as `incidental: [{ module, reason }]` (loaded, not exercised). The gate selects a test by its modules under test only
// (tools/nx/device-owners.mjs), so a loaded module that is missing there never selects the test. A service is named by its dks
// project (the module id) and its crate (`dkrt-svc-<service>`): they select on different changes, so naming one is reported.
// `own`: the id of the module of a module project (its own tests need no module under test). `byId`: id -> { manifest }.
export const checkModuleUnderTestCoverage = (root, recs, modulesUnderTest, byId, own) => {
  const named = new Set(modulesUnderTest ?? []);
  const problems = [];
  for (const rec of recs) {
    const where = rec.files?.join(', ') ?? 'a record without files';
    const incidental = new Map();
    for (const entry of rec.incidental ?? []) {
      if (!entry?.module || !String(entry.reason ?? '').trim())
        problems.push(`an incidental entry of ${root} needs a module and a reason`);
      else incidental.set(entry.module, entry.reason);
    }
    for (const id of rec.modules ?? []) {
      const manifest = byId.get(id)?.manifest;
      if (!manifest || manifest.category === 'test' || id === own || incidental.has(id)) continue;
      const crate = manifest.role === 'service' ? `dkrt-svc-${manifest.service}` : undefined;
      const hasId = named.has(id);
      const hasCrate = crate !== undefined && named.has(crate);
      if (!hasId && !hasCrate) problems.push(`${id}${crate ? ` (and ${crate})` : ''} is loaded by ${where}`);
      else if (crate && hasId !== hasCrate)
        problems.push(`${hasId ? crate : id} is not named although ${hasId ? id : crate} is, for ${where}`);
    }
  }
  if (problems.length)
    throw new Error(
      `${root}: a loaded service or module must be a module under test (implicitDependencies) or listed in the record's incidental [{ module, reason }]:\n  ${problems.join('\n  ')}`,
    );
};

const ALL_DEVICES = ['dt2', 'dn2'];
const KNOWN_DEVICES = ['dt2', 'dn2', 'st'];
// A record's `devices`: a list of device ids, or a capability selector `{ where: 'capabilities.dsp', is: 'sharc' }` or `{ where: 'patch_sets.emulator', contains: 'core/health' }` that names
// the devices whose device data (devices/*.toml) has that value or list element. The one place a selector becomes a list.
export const recordDevices = (devices, workspaceRoot, owner) =>
  devices && !Array.isArray(devices) && typeof devices === 'object' && 'where' in devices
    ? deviceShortsWhere(devices, workspaceRoot, owner)
    : devices;

const unionDevices = (lists) => KNOWN_DEVICES.filter((d) => lists.some((list) => list.includes(d)));

// What a record without `devices` runs on: the intersection of the pack devices of every module it declares (its `modules`, the
// sources of its `aliases`, and the project's own module `ownId` with `projectDevices`), so a device run exists only where all its
// packs can exist. Without a project module the base is the ready-snapshot devices. `moduleDevices(id)`: the pack devices of a
// module, undefined for an id with no manifest. `dropped`: the devices of the base that the intersection loses, with the first
// module that lacks each.
export const defaultDevices = (rec, projectDevices, ownId, moduleDevices) => {
  const base = projectDevices ?? ALL_DEVICES;
  const sets = [];
  if (projectDevices) sets.push([ownId, projectDevices]);
  for (const id of [...(rec.modules ?? []), ...Object.values(rec.aliases ?? {})]) {
    const list = moduleDevices?.(id);
    if (list) sets.push([id, list]);
  }
  const devices = KNOWN_DEVICES.filter((d) => base.includes(d) && sets.every(([, list]) => list.includes(d)));
  const dropped = KNOWN_DEVICES.filter((d) => base.includes(d) && !devices.includes(d)).map((device) => ({
    device,
    module: sets.find(([, list]) => !list.includes(device))[0],
  }));
  return { devices, dropped };
};

// The devices a device test file runs on (docs/TESTING.md "Nx gate"): the `devices` of the runtimeAcceptance records that
// list the file, else the default of its records (`defaultDevices`), else `projectDevices` (the pack devices of a module
// project), else both.
export const fileDevices = (file, recs, projectDevices, workspaceRoot, ownId, moduleDevices) => {
  const own = recs.filter((rec) => rec.files?.includes(file));
  // `"devices": "all"` is every known device, the cold-booting ones included, without naming them
  const declared = own
    .filter((rec) => rec.devices !== undefined)
    .map((rec) => ({
      ...rec,
      devices: rec.devices === 'all' ? KNOWN_DEVICES : recordDevices(rec.devices, workspaceRoot, file),
    }));
  for (const rec of declared)
    if (!Array.isArray(rec.devices) || !rec.devices.length || rec.devices.some((d) => !KNOWN_DEVICES.includes(d)))
      throw new Error(`metadata.runtimeAcceptance devices of ${file} must be a list of ${KNOWN_DEVICES.join(', ')}`);
  const defaults = own.filter((rec) => rec.devices === undefined);
  const list = declared.length
    ? unionDevices(declared.map((rec) => rec.devices))
    : defaults.length
      ? unionDevices(defaults.map((rec) => defaultDevices(rec, projectDevices, ownId, moduleDevices).devices))
      : (projectDevices ?? ALL_DEVICES);
  if (!list.length) throw new Error(`${file} has no device to run on`);
  return list;
};

const fileTargets = (
  name,
  root,
  tests,
  recs,
  imageInput,
  importInputs,
  pythonInputs,
  uploadable = false,
  opts = {},
) => {
  // One key per file: every test file takes the narrow key. The full tier (DIGIKIT_TIER=full, no cache replay) runs these targets.
  // The key follows the type-stripped build of the TypeScript the file imports: the strip task `device-js` of the file (`stripTarget`).
  const stripName = (suffix) => (suffix ? `device-js--${suffix}` : 'device-js');
  const build = (list, recList = recs, siblingTests = [], suffix, stripOut) =>
    deviceParts(root, list, recList, imageInput, importInputs, pythonInputs, uploadable, {
      ...opts,
      // a prover (the basic device check and the canary run it) holds every foundation: a foundation edit reruns it (foundations.mjs `proverRuns`)
      ...(list.some((t) => opts.proves?.(t)) ? { foundations: undefined, proverFoundations: opts.foundations } : {}),
      narrow: true,
      siblingTests,
      stripName: stripName(suffix),
      stripOut: stripOut ?? stripOutput(root, suffix ?? 'all'),
    });
  const one = (parts, strip, suffix) => {
    if (parts.strip) strip[stripName(suffix)] = parts.strip;
    return parts.target;
  };
  if (tests.length === 1) {
    const strip = {};
    const target = one(build(tests), strip);
    return { targets: { [name]: target }, strip };
  }
  const targets = {};
  const strip = {};
  const outs = [];
  for (const test of tests) {
    const suffix = basename(test, '.device.test.ts');
    const child = `${name}--${suffix}`;
    if (targets[child]) throw new Error(`Two device tests of ${root} map to ${child}`);
    const own = recs.filter((rec) => rec.files?.includes(test));
    // A sibling test file is not an input. This file's own closure comes from importInputs.
    targets[child] = one(
      build(
        [test],
        own.length ? own : recs,
        tests.filter((t) => t !== test),
        suffix,
      ),
      strip,
      suffix,
    );
    outs.push(stripOutput(root, suffix));
  }
  // Nx selects a target by its inputs, so the parents keep the inputs of the whole project (the narrow key): the builds of every file.
  const { inputs } = build(tests, recs, [], undefined, outs).target;
  const children = Object.keys(targets);
  targets[name] = { executor: 'nx:noop', inputs, dependsOn: children };
  return { targets, strip };
};

// The cell of one uploadable module (`isUploadable` in module-manifests.mjs): tests/conformance loads that module next to the debug module
// on the shared runtime image and checks the load (`expectModuleLoad`). It is keyed like a narrow device test (deviceInputs, one key
// policy): the module's own pack, the debug pack, the service packs, the digests of the one patch set it boots (`[conformance] patch_set`,
// default emulator), the daemon key and the import closure of tests/conformance. Not the patchkit key, the SDK declarations or the core
// manifests: the packs carry their effect. A service a module needs is known only from its pack (`neededServices` reads the
// `<leaf>.services.json` that `patchkit services` writes, the NEEDS of the file; `requires` names patched-in core modules, not
// services), so the key holds the packs of every shipped service: the cell reruns on a service edit, never misses one.
// `full`: the all-modules variant keeps the full key (every pack, the patchkit binary and the driver packages).
const DEBUG_MODULE = 'digikit/debug';
// The strip tasks the cells follow (`stripTarget`): one per key, defined once on the workspace project, as every cell imports the same tests/conformance closure.
const CONFORMANCE_STRIP = { narrow: 'conformance-js', full: 'conformance-js-full' };
const conformanceKey = (workspaceRoot, full) => ({
  testPaths: globSync(`${CONFORMANCE_DIR}**/*.device.test.ts`, { cwd: workspaceRoot }),
  own: [],
  base: workspaceRoot,
  stripName: `workspace:${full ? CONFORMANCE_STRIP.full : CONFORMANCE_STRIP.narrow}`,
  stripOut: `dist/device-js/${full ? CONFORMANCE_STRIP.full : CONFORMANCE_STRIP.narrow}.js`,
  ...(full ? { patchkitLive: true } : { narrow: true }),
});
/** The `conformance-js` and `conformance-js-full` targets of the workspace project. */
export const conformanceStrips = (workspaceRoot, importInputs) =>
  Object.fromEntries(
    [false, true].map((full) => {
      const opts = conformanceKey(workspaceRoot, full);
      const { stripped } = deviceInputs('.', [], [{}], undefined, importInputs, () => [], false, opts);
      return [full ? CONFORMANCE_STRIP.full : CONFORMANCE_STRIP.narrow, stripTarget(stripped, opts.stripOut)];
    }),
  );
export const conformanceTarget = (
  workspaceRoot,
  root,
  m,
  f,
  importInputs,
  full = false,
  { patchSet, services, serviceIds: ids, shippedServices } = {},
) => {
  // the files of the run: the manifest it reads (not the module's sources)
  const rec = {
    sources: [f],
    modules: full ? [] : [DEBUG_MODULE, ...(shippedServices ?? [])],
    ...(patchSet ? { patchSets: [patchSet] } : {}),
  };
  const opts = {
    ...conformanceKey(workspaceRoot, full),
    moduleId: m.id,
    services,
    serviceIds: ids,
  };
  if (patchSet) checkPatchSets(rec, patchSetNames(workspaceRoot), `${f}: [conformance] patch_set`);
  // The two cells differ in key and prerequisites only: the narrow key of deviceTarget, or the all-modules variant with the wide key that waits on the
  // whole build (DEVICE_IMAGES and patchkit:cli write the image hashes and the patchkit key that the key holds).
  const allModules = full ? deviceInputs(root, [], [rec], undefined, importInputs, () => [], false, opts) : null;
  const parts = full
    ? {
        // what the full key holds is what the run reads: the packs of the module and the debug module, the production port files (the card
        // carries one), the plusdrive binary of the card cache, the `needs` verdicts of the pack reader (pack-needs.ts) and patchkit.wasm (the header decoder)
        dependsOn: [
          'pack',
          'digikit/debug:pack',
          'patchkit:ports',
          'plusdrive-format:cli',
          PACK_VERDICTS,
          ...(allModules.patchkitWasm ? ['patchkit:wasm'] : []),
          opts.stripName,
          // the full key holds every pack: the services' as well
          ...(shippedServices ?? []).map((id) => `${id}:pack`),
          'digi-control:daemons',
          'patchkit:cli',
          IMAGE_BUILD,
          CORE_OBJECTS,
          DEVICE_IMAGES,
          DEVICE_PROFILES,
          SYSTEM_PACKAGE,
        ],
        inputs: allModules.inputs,
        env: { DIGI_PATCHKIT_LIVE: '1' },
      }
    : (({ dependsOn, inputs, options }) => ({ dependsOn, inputs, env: options.env }))(
        deviceTarget(root, [], [rec], undefined, importInputs, () => [], true, opts),
      );
  return {
    executor: 'nx:run-commands',
    cache: true,
    // coverage raw files (DIGI_COVERAGE=1) of this cell: written to, and restored from, the cache entry of the task
    outputs: [`{workspaceRoot}/${coverageDir(root, full ? 'test-conformance-all-modules' : 'test-conformance')}`],
    dependsOn: parts.dependsOn,
    inputs: [...forDevice(parts.inputs, null), { env: 'DIGI_DEVICE' }],
    options: {
      command: cleanCoverage(
        coverageDir(root, full ? 'test-conformance-all-modules' : 'test-conformance'),
        `${EMU_SLOT} pnpm --filter @digi/regression test:conformance`,
      ),
      env: {
        ...parts.env,
        DIGI_COVERAGE_OUT: coverageDir(root, full ? 'test-conformance-all-modules' : 'test-conformance'),
        DIGI_CONFORMANCE_MODULES: m.id,
        DIGI_CONFORMANCE_MANIFEST: f,
        // as tests/conformance/manifests.ts: a dynamic module that is no service runs with the SHARC
        DIGI_EMU_DSP: m.dynamic === true && m.type !== 'tool' && m.type !== 'lfo-shape' ? 'sharc' : 'zero',
      },
      cwd: '.',
    },
  };
};

// The cell of the primary device alone, `test-conformance--<dev>` (the device-run naming of the device tests, so `deviceOfLeaf` and the
// primary-device policy read it): the target of a cell with `DIGI_DEVICE` fixed. The gate's breaking-path addition runs it in place of the
// cell of both devices (tools/nx/gate-selection.mjs); the key is the cell's, with the device in the env.
export const conformanceDeviceRun = (root, cell, device) => ({
  ...cell,
  outputs: [`{workspaceRoot}/${coverageDir(root, `test-conformance--${device}`)}`],
  options: {
    ...cell.options,
    command: cleanCoverage(
      coverageDir(root, `test-conformance--${device}`),
      cell.options.command.replace(/^rm -rf \S+ && export DIGI_COVERAGE=\S+ && /, ''),
    ),
    env: {
      ...cell.options.env,
      DIGI_DEVICE: device,
      DIGI_COVERAGE_OUT: coverageDir(root, `test-conformance--${device}`),
    },
  },
});

// Nodes of the test-only projects (their device targets); appended to `nodes`.
export const testOnlyNodes = (
  workspaceRoot,
  testOwners,
  byId,
  coreBuilds,
  importInputs,
  pythonInputs,
  nodes,
  imageModules,
  foundations,
) => {
  const modulesUnderTestDefined = new Set();
  const provers = proverRuns(workspaceRoot);
  for (const [file, config] of testOwners) {
    const root = dirname(file);
    const tests = globSync('**/*.device.test.ts', { cwd: join(workspaceRoot, root) })
      .filter(
        (t) =>
          !t.endsWith('.manual.device.test.ts') &&
          !testOwners.some(([pf]) => dirname(pf).startsWith(root + '/') && join(root, t).startsWith(dirname(pf) + '/')),
      )
      .toSorted();
    if (!tests.length) continue;
    const recs = records(join(workspaceRoot, root));
    checkRecordsCover(root, recs, tests);
    checkRecordPatchSets(root, recs);
    checkModuleUnderTestCoverage(root, recs, config.implicitDependencies, byId, undefined);
    // Explicit fixture images build only their manifest requirements; ordinary owners keep the default image.
    const patchRoots = [...new Set(recs.flatMap((rec) => rec.patchModules ?? []))];
    const patchIds = patchRoots.length
      ? manifestClosure(byId, patchRoots).map((file) => read(workspaceRoot, file).module.id)
      : undefined;
    const guard = guardRuns(workspaceRoot);
    const targetName = config.tags.includes('tier:full') ? 'test-device-full' : 'test-device';
    if (targetName === 'test-device' && !config.implicitDependencies?.length && !patchRoots.length)
      throw new Error(
        `Test-only project ${config.name}: the narrow key needs the module under test module; name it in implicitDependencies`,
      );
    // a module that goes on the card as a pack: a service (`role`) or an uploadable module
    const services = serviceIds(byId);
    const packed = (id, manifest) => isUploadable(manifest) || services.has(id);
    // modules under test that are built to objects (`moduleUnderTestRoots`): their bytes reach the run through the image hashes (`devices`: the devices whose
    // image holds the module under test) or, for a module under test that is packed (`pack`: a service or content module), through its pack output. A module under test
    // with neither keeps `production`. The files of the others are the named input `moduleUnderTestFiles` of the module under test, defined here once.
    const moduleUnderTestRoots = Object.fromEntries(
      (config.implicitDependencies ?? [])
        .filter((id) => byId.has(id))
        .map((id) => [id, { manifest: byId.get(id).manifest, devices: [...(imageModules.get(id) ?? [])].toSorted() }])
        .filter(([id, { manifest, devices }]) => (coreBuilds.has(id) && devices.length) || packed(id, manifest))
        .map(([id, { manifest, devices }]) => [id, { devices, pack: packed(id, manifest) }]),
    );
    for (const id of Object.keys(moduleUnderTestRoots)) {
      const moduleUnderTestFile = byId.get(id).file;
      if (!modulesUnderTestDefined.has(id)) {
        modulesUnderTestDefined.add(id);
        nodes.push([
          moduleUnderTestFile,
          {
            projects: {
              [dirname(moduleUnderTestFile)]: moduleUnderTestFilesInput(dirname(moduleUnderTestFile), workspaceRoot),
            },
          },
        ]);
      }
    }
    const targets = deviceTargets(
      targetName,
      root,
      tests,
      recs,
      patchIds ? { input: 'production', projects: patchIds } : null,
      importInputs,
      pythonInputs,
      false,
      {
        moduleDevices: (id) => (byId.has(id) ? packDevices(byId.get(id).manifest) : undefined),
        // the modules the test loads; a crate project named in `implicitDependencies` (`dkrt-svc-lfo`) is an Nx edge only: its code reaches the run
        // through the pack, the object and the address map, and its raw files would re-key the test by a move that leaves those bytes alone
        modulesUnderTest: (config.implicitDependencies ?? []).filter((id) => byId.has(id)),
        moduleUnderTestRoots,
        services: serviceLeaves(byId),
        serviceIds: services,
        foundations: foundations(),
        proves: (test) => isProverFile(provers, config.name, test),
        base: workspaceRoot,
        buildGuard: (run) => guard.has(`${config.name}:${run}`),
      },
    );
    for (const target of Object.values(targets)) {
      if (!target.options || !target.dependsOn) continue; // the no-op parent and the strip tasks
      if (patchIds)
        target.dependsOn = target.dependsOn.flatMap((dependency) =>
          dependency === IMAGE_BUILD
            ? patchIds.filter((id) => coreBuilds.has(id)).map((id) => `${id}:build-objects`)
            : [dependency],
        );
      if (targetName === 'test-device-full') target.options.env = { ...target.options.env, DIGIKIT_TIER: 'full' };
    }
    const aliasesTarget = packAliasesTarget(workspaceRoot, byId, recs);
    if (aliasesTarget) targets['pack-aliases'] = aliasesTarget;
    nodes.push([file, { projects: { [root]: { name: config.name, root, tags: config.tags, targets } } }]);
  }
};
