// What a device test's cache key contains. It does not hold the shape of the targets (device-tests.mjs).
// Three keys exist:
// - full key (DEVICE_INPUTS): all shared reads plus the built outputs, including the patchkit binary (the `-all` conformance targets);
// - merge key: only the bytes the test loads (the image hashes and the daemon key of its device, its packs) plus the reads its
//   import closure needs, without the files of the other devices (test-conformance);
// - narrow key: the same bytes (image hashes, daemon key), the packs the test loads, and its imports (every device test file).
// Merge and narrow keys hold only the artifacts the test loads, its own test files and setup (`ownFiles`), its records' `sources`,
// its import closure and DRIVER_SUBJECT_FILES; the conformance merge key is built by the same function (`deviceInputs`).
// Builds key on sources, tests key on what they run: no merge or narrow key holds a source file of the project or its subject.
// Python tool inputs: the import closure (py-imports.mjs) of the `.py` tools a record lists in its `sources`. A test that
// runs a new Python tool must list it there.
import { existsSync, globSync, readdirSync, readFileSync } from 'node:fs';
import { basename, dirname, join, posix } from 'node:path';
import { cellShorts, deviceStems, noDspShorts, nonCellGlobs, otherFiles, otherShorts } from './device-files.mjs';
import { patchSetsOf } from './device-tables.mjs';
import { loadDevices } from '../../packages/devices/src/node.ts';
import { acceptancePortFiles, portFolder } from '../../packages/devices/src/ports-node.ts';
import { testSourceGlobs } from './test-source.mjs';
import { DRIVER_ROOTS, driverSubjectsOf } from './driver-subjects.mjs';
import { SHARED_SDK_INPUTS } from './module-build.mjs';
import { BUILD_SOURCES, notBuildFiles } from './not-build-inputs.mjs';

// The port files the card cache hashes (`acceptancePortFiles`, the one list, per device), as workspace inputs; `devices/*.toml` is in every key
// already. The marker holds the workspace base; `forDevice` expands it: a half takes its own device's acceptance port, the no-op parent every device's.
const CARD_PORTS = Symbol('card-ports');
/** Globs of the port folders of every device except `device` (every firmware of each, patch ports included): the folder name comes from `portFolder`, as the card ports'. */
export const otherPortGlobs = (device, workspaceRoot) =>
  otherShorts(device, workspaceRoot).map((short) => `ports/${portFolder(short, '*')}/**/*`);
const cardIdentityPorts = (base = process.cwd(), device = undefined) =>
  acceptancePortFiles(loadDevices(join(base, 'devices')), base, device).map(workspaceFile);

export const PACK_NEEDS = '{workspaceRoot}/tests/regression/runtime/pack-needs.ts';
// The module that puts the system package on every card the harness builds (system-package.ts): a narrow key holds the package when its closure imports it.
export const SYSTEM_PACKAGE_USER = '{workspaceRoot}/packages/test-support/src/card/system-package.ts';
export const SYSTEM_PACKAGE_FILE = 'dist/syspkg/runtime/system.dksp';
// The card cache: it names a card by a hash of the plusdrive binary and of the builder sources it lists in BUILDER_SOURCES, so a test whose closure imports it reads both.
export const CARD_CACHE_USER = '{workspaceRoot}/packages/test-support/src/card/card-cache.ts';
const CARD_CACHE_DIR = 'packages/test-support/src/card';
const PLUSDRIVE_FILE = 'dist/plusdrive/plusdrive';
/** The workspace paths of the `BUILDER_SOURCES` of card-cache.ts (relative to its folder there; a file that does not exist counts as absent in the hash and is no input). */
export const cardBuilderSources = (base = '.') => {
  const text = readFileSync(join(base, CARD_CACHE_DIR, 'card-cache.ts'), 'utf8');
  const list = /const BUILDER_SOURCES = \[([^\]]*)\]/.exec(text)?.[1];
  if (!list) throw new Error('card-cache.ts: BUILDER_SOURCES not found (device-test-keys.mjs reads it)');
  return [...list.matchAll(/'([^']+)'/g)].map(
    ([, name]) => `{workspaceRoot}/${posix.normalize(`${CARD_CACHE_DIR}/${name}`)}`,
  );
};

// Files that tests read by path and do not import. The import walk (ts-imports.mjs) cannot see them.
// Extend this list when a test reads a new file; a file only one record's tests read goes in that record's `sources`.
// SHARED_READS are files that every device test may read and the built bytes do not carry.
export const workspaceFile = (file) => `{workspaceRoot}/${file}`;
const DEVICE_FILE = { file: 'devices/**/*.toml' };
const SHARED_READS = [
  // tests/regression/runtime/device-data.ts reads the profiles and the generated port files
  DEVICE_FILE,
  // The port folders: a card-cache closure holds exactly the files the card cache hashes (`cardIdentityPorts`), not this glob. The glob is an
  // input of a key that runs patchkit live (it reads the folder of the firmware it patches), of a Python-tool record and of the full and merge keys.
  // `readers`: the one test-support module that reads a port by name (the anchors, regions and bulk addresses of any firmware it is asked for;
  // memory-cell.ts reaches it by import). A half keeps only its own device's folders (`OTHER_DEVICE_PORTS`). The card cache's ports are the marker `CARD_PORTS`.
  { file: 'ports/*-*/**/*.toml', readers: ['packages/test-support/src/emulator/device-data.ts'], python: true },
  // The firmware declarations (ports/fw) are read at run time by two test helpers (one file each) and by the Python tools a record lists
  // in `sources` (pk_services.py runs `patchkit port build`: `python`). The patchkit commands the tests run live (pack, synth-dkm, apply, ...)
  // read only the port folders (ports/<device>-<version>/) (`live: false`: patchkit live is no reason), the daemon never reads them (test_emud_key.py), and the built bytes
  // carry their effect: a comment or `users` edit moves no other test's key.
  { file: 'ports/fw/**/*.toml', readers: [], python: true, live: false },
  { file: 'ports/fw/menu.toml', readers: ['packages/test-support/src/boot-window.ts'], live: false },
  { file: 'ports/fw/window.toml', readers: ['tests/regression/runtime/choice-window.ts'], live: false },
  // the manifests of the core modules: `patchkit apply` reads them with the objects (the image, plan and address map in
  // dist/bytes/images-<device>.sha256 carry the effect); only the memaudit helper reads them itself
  { file: '{runtime,services}/**/module.toml', readers: ['tests/regression/runtime/memaudit-kit.ts'] },
  // upload-kit.ts reads the runtime version and the `since` of the imports
  { file: 'sdk/decl/version.toml', readers: ['tests/regression/runtime/upload-kit.ts'] },
  { file: 'sdk/decl/imports/*.toml', readers: ['tests/regression/runtime/upload-kit.ts'] },
  // synth.ts reads the machine types and the constants of the boot info
  { file: 'runtime/platform/rows/types.toml', readers: ['tests/regression/runtime/synth.ts'] },
  { file: 'runtime/core/abi.toml', readers: ['tests/regression/runtime/synth.ts'] },
  // the layout of the runtime's memory cell, read by the guest memory readers
  { file: 'runtime/core/memory.toml', readers: ['packages/test-support/src/guest/memory-cell.ts'] },
];
export const TEST_READS = [
  // fixture files
  '{workspaceRoot}/runtime/core/tests/fixtures/safe-*.bin',
  '{workspaceRoot}/tests/fixtures/sharc/**/*.json',
  // the Vitest run itself
  '{workspaceRoot}/tests/regression/vitest.config.ts',
  '{workspaceRoot}/tests/regression/tsconfig.json',
  '{workspaceRoot}/tests/regression/package.json',
  // read at run time by runtime-plan.ts and pack-needs.ts
  '{workspaceRoot}/tests/regression/runtime/image-roots.json',
  '{workspaceRoot}/tests/regression/runtime/needs-packs.json',
];
// Full keys list every shared file. A merge key lists a file only when the test (its import closure) reads it, or runs patchkit
// live: the other effects of the file are in the bytes the key hashes.
const NON_CELL = nonCellGlobs();
const NODE_REGISTRY = workspaceFile('packages/devices/src/node.ts');
// A narrow key (not patchkit live) holds the device files by their digests (`images-<stem>-profile.sha256`, `images-<device>-set-<set>.sha256`,
// device-images.mjs), not as raw files: the raw inputs left are the companions of each device (`devices/<stem>-*.toml`) and the files of the
// folders below `devices/`. A key of a device file's edit that only moves a patch set follows that set's digest and nothing else.
const PROFILE_DIGESTS = 'dist/bytes/images-*-profile.sha256';
const splitDeviceReads = () => [
  { file: 'devices/*/**/*.toml' },
  ...deviceStems().map((stem) => ({ file: `devices/${stem}-*.toml` })),
];
// The built digests of a narrow key's device bytes: the daemon key, the profile digests of every device file (the registry loads them all), the
// device's static `--modules` roots, and the sets the record declares.
export const narrowBytes = (recs) => [
  DAEMON_TEST_KEY,
  PROFILE_DIGESTS,
  'dist/bytes/images-{device}-roots.sha256',
  ...[...new Set(recs.flatMap(patchSetsOf))].sort().map((set) => `dist/bytes/images-{device}-set-${set}.sha256`),
];
// `python`: the record lists Python tools in `sources`. A shared read with `readers` is an input of a key whose import closure holds a
// reader, of a key that runs patchkit live (unless the read has `live: false`) and, with `python: true`, of a key that runs Python tools.
const sharedReads = (imports = null, patchkitLive = false, split = false, python = false) => {
  const files = SHARED_READS.flatMap((read) => (split && read === DEVICE_FILE ? splitDeviceReads() : [read]))
    .filter(
      ({ readers, python: byPython, live }) =>
        !imports ||
        !readers ||
        (patchkitLive && live !== false) ||
        (python && byPython) ||
        readers.some((reader) => imports.includes(workspaceFile(reader))),
    )
    .map(({ file }) => workspaceFile(file));
  // devices without a cell are no input, unless the test loads the whole registry (packages/devices node.ts reads every file)
  const registry = imports?.includes(NODE_REGISTRY);
  return registry ? files : [...files, ...NON_CELL.map((glob) => `!{workspaceRoot}/${glob}`)];
};
export const READ_BY_TESTS = [...sharedReads(), ...TEST_READS];

// Core-change policy. A change runs all device tests of the projects it edits. Every device test file has a narrow key
// (its own folder, test code and loaded packs), so a change that reaches it only through shared inputs (other core modules,
// SDK, device profiles, patchkit, the daemon) replays its last result. `mise run test:full` runs every `test-device` file
// uncached with DIGIKIT_TIER=full.
// Vitest runs this file before each test file (`setupFiles`), so no test imports it.
export const VITEST_SETUP = 'tests/regression/setup-temp.ts';

// Cache inputs of test-device and test-conformance. Two sets exist:
// - full (DEVICE_INPUTS plus the image input and every pack output): the `test-conformance-all` and `stock-all` twins;
// - narrow (narrowDeviceInputs): every device test file. It drops the SDK, device profiles, committed
//   core objects, the image input and the blanket pack outputs, and keeps the packs the test loads (and, for a
//   test-only project, `production` of its subject modules).
// A key covers what the run consumes:
// - the imports of the test files and of the Vitest setup file (importInputs, a closure over TypeScript sources);
// - the outputs of the pack, CLI and daemons targets (dependentTasksOutputFiles; dist/daemons.json names the
//   content-keyed daemon), and the production files of the core modules of the patched image (imageInput);
// - the module itself (`production` of the project: its sources, without tests/ and docs) in a full key only;
// - the files in READ_BY_TESTS, the SDK, config/emulator.json (sets SHARC_* env) and each record's `sources`;
// - the firmware and ready dirs via device-inputs.mjs, and the env switches below.
// A package or a harness file that no test imports is not an input.
// Inputs of both sets.
// The firmware images, ready dirs and sample card: the bare command hashes every device's; `forDevice` narrows a half's to its own
// (`--device <short>`). Loading the registry (node.ts) reads the device files, never a device's firmware or ready dir.
const FIRMWARE_COMMAND = 'node tools/nx/device-inputs.mjs';
const DEVICE_FIRMWARE = Symbol('device-firmware');
export const DEVICE_COMMON = [
  'jsToolchain',
  DEVICE_FIRMWARE,
  { env: 'DIGI_EMU_FAST' },
  { env: 'DIGI_NO_PROGRESS_POLLS' },
  // quick or full tier (tests/regression/runtime/devices.ts FULL_TIER): selects which tests run.
  { env: 'DIGIKIT_TIER' },
  { env: 'DIGI_PK_READY_DT2_117' },
  { env: 'DIGI_PK_READY_DN2_112' },
  { env: 'SHARC_FAST_REGIONS' },
  { env: 'SHARC_FAST_REGIONS_2' },
  { env: 'SHARC_BLOCKTRANS' },
  { env: 'SHARC_BLOCKTRANS_2' },
  { env: 'SHARC_FAST_FALLBACK_REGIONS' },
  { env: 'SHARC_FAST_FALLBACK_REGIONS_2' },
  { env: 'SHARC_FAST_AUTO' },
  { env: 'UPDATE_GOLDENS' },
  // guest coverage (docs/TESTING.md "Coverage"): a run with it on writes profiles that a run without it does not, so the two never share a result
  { env: 'DIGI_COVERAGE' },
  '{workspaceRoot}/config/emulator.json',
];
// Full set: what the run consumes is the built bytes (the image hashes, the packs, the tool binaries), not the sources
// they are made from. A source edit that leaves these bytes alone changes no key.
export const outputFiles = (globs) => globs.map((glob) => ({ dependentTasksOutputFiles: glob, transitive: true }));
const SHARED_BUILT = [
  'dist/bytes/core-objects.sha256',
  'dist/modules/*/*.dkm',
  'dist/modules/*/*.dks',
  // the sidecars of a pack (`<leaf>.services.json`, `<leaf>.addrmap.json`): tests read them besides the pack
  'dist/modules/*/*.services.json',
  'dist/modules/*/*.addrmap.json',
  // per device: `forDevice` takes a half's own ports and every device's in a full key
  'dist/ports/{device}-*.dkport',
  'dist/ports-test/{device}-*.dkport',
  'dist/plusdrive/plusdrive',
  'apps/web/public/dksample.wasm',
  // the system package on every test card (the full and merge keys; a narrow key adds it when it imports system-package.ts)
  SYSTEM_PACKAGE_FILE,
];
// The binaries that move with every edit of the patchkit sources, whatever bytes the edit packs: the patchkit CLI, and the daemon
// (dist/daemons.json holds the path of the store entry, which is keyed on the patchkit sources too).
const DAEMONS_FILE = 'dist/daemons.json';
const PATCHKIT_BINARIES = ['dist/patchkit/patchkit', DAEMONS_FILE];
// What a test result follows when it does not run patchkit itself: the patched images, plans and address maps, and the daemon's guest key
// (`emud_key.guest_key_of`, written by `verify_build daemons`: the daemon key without the sources that only patchkit reads, without the files of
// the other devices and without the host plumbing, plus SCHEMA_VERSION and SNAPSHOT_FORMAT). Both files are per device: `{device}` is replaced for each half by `forDevice`.
const DAEMON_TEST_KEY = 'dist/bytes/daemon-test-{device}.key';
const DAEMON_NODSP_HASH = 'dist/bytes/daemon-nodsp.sha256';
const MERGE_BYTES = ['dist/bytes/images-{device}.sha256', DAEMON_TEST_KEY];
// A full key holds no per-device file: the aggregate image hashes of all devices (`patchkit:device-images`) stand for the patched images a test reads
// through dist/bytes/images/ (the plan and address map files and `images.sha256` itself).
const IMAGE_HASHES = 'dist/bytes/images.sha256';
export const BUILT_OUTPUTS = outputFiles([...SHARED_BUILT, ...PATCHKIT_BINARIES, IMAGE_HASHES]);
// Merge keys: the same without the binaries; a test that runs patchkit live (PATCHKIT_LIVE) follows the patchkit key of its device instead
// (tools/nx/patchkit-key.mjs, written by `patchkit:cli`): the sources patchkit was built from, without the other devices' files.
// `{device}` is replaced for each half by `forDevice`.
export const PATCHKIT_TEST_KEY = 'dist/bytes/patchkit-test-{device}.key';
// Stands for a subject built into the device images: `forDevice` takes its fileset and image hashes on the halves whose image holds it.
const IMAGE_SUBJECT = Symbol('image-subject');
// Stands for the patchkit key of a half whose device has no prebuilt images (no `[acceptance]` cell, `hasPrebuiltImages` in
// packages/test-support/src/firmware-inputs.ts, `cellShorts` here): that device builds its image with patchkit in every session. `forDevice` expands it per half.
export const PATCHKIT_IF_NO_IMAGES = Symbol('patchkit-if-no-images');
// Stands for the negative globs of the files of the other devices; `forDevice` expands it.
export const OTHER_DEVICE_FILES = '!{workspaceRoot}/{other-device-files}';
// Stands for the negative globs of the port folders of the other devices; `forDevice` expands it. A half keeps the ports of its own device
// whether or not its closure loads the whole registry (node.ts reads devices/*.toml, never a port).
export const OTHER_DEVICE_PORTS = '!{workspaceRoot}/{other-device-ports}';
export const MERGE_OUTPUTS = outputFiles([...SHARED_BUILT, ...MERGE_BYTES]);
// A test whose import closure holds one of these runs patchkit (every module that executes it imports patchkit.ts, or is listed):
// its key follows patchkit (the patchkit key of the half; the binary only in a full key). Only runtime-plan.ts does not count: it runs
// `apply --set`, and its image, plan and address map are hashed in dist/bytes/images-<device>.sha256. (An explicit module list goes
// through runtime-plan-modules.ts, which imports patchkit.ts.)
export const PATCHKIT_LIVE = ['tests/regression/runtime/patchkit.ts'].map((file) => `{workspaceRoot}/${file}`);
export const DEVICE_INPUTS = [...READ_BY_TESTS, ...BUILT_OUTPUTS, ...DEVICE_COMMON];
// A test whose import closure holds one of these loads apps/web/public/patchkit.wasm whatever its record declares: `wb transfer`, or the module
// installer (`nodeHeaderReader`). The target depends on `patchkit:wasm` and the key holds the wasm.
export const PATCHKIT_WASM_USERS = [
  'tests/regression/runtime/transfer-cli.ts',
  'tests/regression/runtime/module-install.ts',
].map((file) => `{workspaceRoot}/${file}`);
// `moduleStorePathOf` decodes the header of a pack the test puts on a card (the rig's module-artifact, the dev card). The packs of a narrow key are the
// declared ones (`declaredPackIds`, guarded by DIGI_DECLARED_ARTIFACTS), so a half that declares none never reaches the decoder: it keeps the wasm out of
// its key and of its dependencies. Full and merge keys, which hold every pack, keep it.
export const PATCHKIT_WASM_DECODER = ['packages/test-support/src/module-path.ts'].map(
  (file) => `{workspaceRoot}/${file}`,
);

export const mergeDeviceInputs = (imports, patchkitLive, python = false) => [
  ...sharedReads(imports, patchkitLive, false, python),
  ...TEST_READS,
  ...MERGE_OUTPUTS,
  ...(patchkitLive ? outputFiles([PATCHKIT_TEST_KEY]) : []),
  // a half reads the files of its own device; a test that loads the whole registry (node.ts) reads them all
  ...(imports?.includes(NODE_REGISTRY) ? [] : [OTHER_DEVICE_FILES]),
  OTHER_DEVICE_PORTS,
  ...DEVICE_COMMON,
];

// The inputs of one half: `device` (a device short) fills the placeholders of the per-device files and expands the other devices' files
// into negative globs; null (the no-op parent of the halves) takes the files of every device and no exclusion. A full key holds no
// placeholder: unchanged.
export const forDevice = (inputs, device) => {
  const noDsp = new Set(noDspShorts());
  const cells = new Set(cellShorts());
  return inputs.flatMap((input) => {
    if (input === PATCHKIT_IF_NO_IMAGES)
      return device === null || !cells.has(device) ? forDevice(outputFiles([PATCHKIT_TEST_KEY]), device) : [];
    const subject = input?.[IMAGE_SUBJECT];
    if (subject)
      return forDevice(
        device === null || subject.devices.includes(device)
          ? [...subject.inImage, ...(device === null ? subject.built : [])]
          : subject.built,
        device,
      );
    if (input === DEVICE_FIRMWARE)
      return [{ runtime: device ? `${FIRMWARE_COMMAND} --device ${device}` : FIRMWARE_COMMAND }];
    if (input && typeof input === 'object' && CARD_PORTS in input)
      return cardIdentityPorts(input[CARD_PORTS], device ?? undefined);
    if (input === OTHER_DEVICE_FILES) return device ? otherFiles(device).map((glob) => `!{workspaceRoot}/${glob}`) : [];
    if (input === OTHER_DEVICE_PORTS)
      return device ? otherPortGlobs(device).map((glob) => `!{workspaceRoot}/${glob}`) : [];
    const pattern = input?.dependentTasksOutputFiles;
    // the full key holds dist/daemons.json, which has no entry for a device without a DSP: its half holds the no-DSP daemon hash
    if (pattern === DAEMONS_FILE && device && noDsp.has(device))
      return [{ ...input, dependentTasksOutputFiles: DAEMON_NODSP_HASH }];
    if (typeof pattern === 'string' && pattern.includes('{device}')) {
      // a device without a SHARC DSP has no daemon-test-<device>.key (`verify_build daemons` builds the DSP devices): its daemon is the
      // build of `digi-control:daemon-nodsp`, and the half follows the hash of that binary
      const file = device && noDsp.has(device) && pattern === DAEMON_TEST_KEY ? DAEMON_NODSP_HASH : pattern;
      return [{ ...input, dependentTasksOutputFiles: file.replaceAll('{device}', device ?? '*') }];
    }
    return [input];
  });
};
// Tests that run `patchkit build` or `pack` at run time, or patch with explicit fixture modules, compile sources:
// they keep the SDK and the toolchain as inputs (record flag `compiles`, `patchModules`, or any Python tool the test names: the Python devtools may build or pack).
export const COMPILE_INPUTS = [...SHARED_SDK_INPUTS, '{workspaceRoot}/tools/patchkit/toolchain/**/*'];
// The pack outputs of module ids (`.dks` for a service leaf, else `.dkm`; `services`: the set of `serviceLeaves`).
export const packOutputs = (ids, services) =>
  [...new Set(ids.map((id) => id.split('/').at(-1)))].flatMap((leaf) =>
    [services?.has(leaf) ? 'dks' : 'dkm', 'services.json', 'addrmap.json'].map((ext) => ({
      dependentTasksOutputFiles: `dist/modules/*/${leaf}.${ext}`,
      transitive: true,
    })),
  );
// The module ids whose packs a narrow key holds: the project's own module (when uploadable), the records' modules and their alias packs.
export const declaredPackIds = (recs, uploadable, opts = {}) => [
  ...(uploadable && opts.moduleId ? [opts.moduleId] : []),
  ...recs.flatMap((r) => [...(r.modules ?? []), ...Object.keys(r.aliases ?? {})]),
];
// A narrow key holds the port files (dist/ports, dist/ports-test) when a record loads a service.
export const declaresPorts = (recs, opts = {}) =>
  recs.some((r) => (r.modules ?? []).some((id) => opts.services?.has(id.split('/').at(-1))));
// The artifacts a task may load, for tests/regression/runtime/declared-artifacts.ts (DIGI_DECLARED_ARTIFACTS): `*` when the key holds every
// pack and port file (full and merge keys), else the packs, subject packs and ports of the narrow key. Keep in step with `deviceInputs`.
export const declaredArtifacts = (recs, uploadable, opts = {}) => {
  if (!opts.narrow) return '*';
  const ids = [
    ...declaredPackIds(recs, uploadable, opts),
    ...(opts.subjects ?? []).filter((id) => opts.subjectRoots?.[id]?.pack),
  ];
  const leaves = [...new Set(ids.map((id) => id.split('/').at(-1)))].sort();
  return [
    ...leaves.map((leaf) => `pack:${leaf}`),
    ...(declaresPorts(recs, opts) ? ['port', 'port-test'] : []),
    // `opts.wasm`: the key holds patchkit.wasm (`deviceInputs` returns it as `patchkitWasm`)
    ...(opts.wasm ? ['wasm'] : []),
  ].join(',');
};
// Directories of a module project that its objects are built from (see the pack and image outputs).
export const builtSourceExclusions = (root, base = '.') =>
  ['src', 'include', 'fit', 'sdk']
    .filter((dir) => existsSync(join(base, root, dir)) && !root.includes('/tests'))
    .map((dir) => `!{projectRoot}/${dir}/**/*`);

// The files of a test-only project that is a tests directory (`runtime/core/tests`): its setup and fixtures. A module project
// holds none: its tests reach the run through the import closure and the records' `sources`.
export const ownFiles = (root, base = '.') =>
  root.split('/').at(-1) === 'tests' || root.includes('/tests/')
    ? [
        `{workspaceRoot}/${root}/**/*`,
        `!{workspaceRoot}/${root}/project.json`,
        ...nestedProjectDirs(root, base).map((d) => `!{workspaceRoot}/${root}/${d}/**`),
      ]
    : [];

// The directories below `root` that hold a project.json: nested projects keep their own files and key. Scanned on every
// graph build (no cache: a long-lived Nx daemon must see a project added since); node_modules is not walked.
const nestedProjectDirs = (root, base) =>
  globSync('**/project.json', { cwd: join(base, root), exclude: (path) => basename(path) === 'node_modules' })
    .map((f) => dirname(f))
    .filter((d) => d !== '.')
    .sort();

// What a test-only project hashes of a module subject that is built into the image: its files without the directories its
// objects are built from (the image hashes hold those). `{ input: 'production', projects }` cannot take exclusions, so the
// subject is a plain fileset: Nx evaluates it per hash, a directory added later is in the key without a graph rebuild.
// The exclusions of nested projects (project.json) and crates (Cargo.toml) are computed here, at graph time: a new project adds a
// project.json and rebuilds the graph. Tests, Markdown, surface baselines and test-named Rust files stay out like in `production`.
// The files of another test project below the subject: its code and configuration. Its data files (`runtime/core/tests/fixtures/*.bin`) stay in the
// fileset, because Nx exclusions are global and would otherwise drop them from the key of the test that reads them (an edit of one selects the tests that
// share the subject, never fewer).
const otherTests = (dir) => `!{workspaceRoot}/${dir}/**/*.{ts,tsx,mjs,json,toml,rs}`;
export const subjectInputs = (root, base = '.', keep = null) => {
  const nested = globSync('**/{project.json,Cargo.toml}', { cwd: join(base, root) })
    .map((f) => dirname(f))
    .filter((d) => d !== '.' && !['src', 'include', 'fit', 'sdk', 'build', 'tests'].includes(d.split('/')[0]));
  // Exclusions are global in Nx: a negated `tests` glob would also drop the files of a test project that sits inside the
  // subject (`runtime/core/tests/capacity` in `runtime/core`), its own test files and setup. For such a project the
  // test directories are excluded entry by entry, leaving the path to `keep` (its root, relative to the subject) out.
  // Nx cannot re-include a path below a negated glob (checked with `show target inputs --check`: the exclusion wins), so the
  // listing is a snapshot taken when the graph is built. A plain file or directory added under a test directory of the subject
  // stays an input of the nested project's key (over-selection, never a missed test) until the graph rebuilds, which any
  // project.json or module.toml change does, and a new test file is registered in one.
  const inside = keep?.startsWith(`${root}/`) ? keep.slice(root.length + 1) : null;
  const around = (dir) => {
    const here = join(base, root, dir);
    return readdirSync(here, { withFileTypes: true }).flatMap((e) => {
      const rel = `${dir}/${e.name}`;
      if (rel === inside) return [];
      if (inside.startsWith(`${rel}/`)) return around(rel);
      return [e.isDirectory() ? otherTests(`${root}/${rel}`) : `!{workspaceRoot}/${root}/${rel}`];
    });
  };
  const testDirs = inside
    ? globSync('**/tests', { cwd: join(base, root) }).filter(
        (d) => !d.startsWith('node_modules/') && !d.includes('/node_modules/'),
      )
    : [];
  const carved = testDirs.flatMap((d) =>
    d === inside ? [] : inside.startsWith(`${d}/`) ? around(d) : [otherTests(`${root}/${d}`)],
  );
  return [
    `{workspaceRoot}/${root}/**/*`,
    ...['src', 'include', 'fit', 'sdk', 'build', ...(inside ? [] : ['tests'])].map(
      (d) => `!{workspaceRoot}/${root}/${d}/**`,
    ),
    ...[...new Set(nested)].sort().map((d) => `!{workspaceRoot}/${root}/${d}/**`),
    // nested test projects below `tests` (not the project itself, nor a directory it sits in)
    ...(inside
      ? nestedProjectDirs(root, base)
          .filter((d) => d.startsWith('tests/') && d !== inside && !inside.startsWith(`${d}/`))
          .map((d) => otherTests(`${root}/${d}`))
      : []),
    ...notBuildFiles(`{workspaceRoot}/${root}`),
    // the Nx project file of the subject: a target edit changes the task's own hash, no test reads the file
    `!{workspaceRoot}/${root}/project.json`,
    // a pack stages its crate from the patchkit sources; no test reads the manifests
    `!{workspaceRoot}/${root}/Cargo.{toml,lock}`,
    ...(inside
      ? [...new Set(carved)].sort().concat(
          // the rule's globs without the one of the `tests` directory: a path segment of the pattern, not a text match
          testSourceGlobs(`{workspaceRoot}/${root}`).filter(
            (g) => !g.slice(`!{workspaceRoot}/${root}/`.length).split('/').includes('tests'),
          ),
        )
      : testSourceGlobs(`{workspaceRoot}/${root}`)),
  ];
};

// The leaves of the modules with role "service": they pack to `.dks`, every other module to `.dkm`. `byId`: id -> { manifest }.
export const serviceLeaves = (byId) =>
  new Set([...byId].filter(([, { manifest }]) => manifest.role === 'service').map(([id]) => id.split('/').at(-1)));

// A service goes on a card as packed, with the port file of the firmware (`patchkit:ports`, dist/ports): a device test that selects a service depends on that target.
// `serviceIds`: the ids of the modules with role "service".
export const serviceIds = (byId) =>
  new Set([...byId].filter(([, { manifest }]) => manifest.role === 'service').map(([id]) => id));

// The code a device test drives the device with. Its own host tests cover it: merge and narrow keys leave it out;
// full keys (the conformance twins) keep it. Exception: DRIVER_SUBJECT_FILES.
export { DRIVER_ROOTS, driverSubjectsOf };
// Files under the driver roots that stay in every key (merge, narrow, full): the protocol and log layout, the stock
// MidiRpc protocol, the emulator launch and its settings, the panel key codes. A change here changes what a device test sends or reads.
export const DRIVER_SUBJECT_FILES = [
  'packages/dk-session/src/gen_proto.ts',
  'packages/dk-session/src/gen_bulk.ts',
  'packages/dk-session/src/gen_host_dir.ts',
  'packages/dk-session/src/host-directory.ts',
  'packages/dk-session/src/runtime-log.ts',
  'packages/dk-session/src/log-names.ts',
  'packages/dk-session/src/runtime-events.ts',
  'packages/dk-session/src/rpcdata.ts',
  'packages/dk-session/src/rpcfiles.ts',
  'packages/test-support/src/session.ts',
  'packages/test-support/src/emulator-config.ts',
  'packages/test-support/src/keys.ts',
  'packages/test-support/src/scheduled-turns.ts',
];
// Folders under the driver roots that stay in every key like DRIVER_SUBJECT_FILES: the protocol numbers, a file per message family (a new family needs no edit).
export const DRIVER_SUBJECT_DIRS = ['packages/dk-session/src/gen_proto/'];
// The folders of packages/test-support that hold what the harness builds the run with (the rig, the card builders, the daemon start, the
// write safety, the guest readers). They were tests/regression/runtime, which stays an input of every key, so they stay one.
export const HARNESS_DIRS = ['emulator', 'rig', 'card', 'safety', 'guest'].map(
  (dir) => `packages/test-support/src/${dir}/`,
);
// `imports` in the form of importInputs (`{workspaceRoot}/<path>`) without the files of DRIVER_ROOTS, except DRIVER_SUBJECT_FILES and HARNESS_DIRS.
export const withoutDriver = (imports) =>
  imports.filter(
    (p) =>
      DRIVER_SUBJECT_FILES.some((f) => p === `{workspaceRoot}/${f}`) ||
      DRIVER_SUBJECT_DIRS.some((dir) => p.startsWith(`{workspaceRoot}/${dir}`)) ||
      HARNESS_DIRS.some((dir) => p.startsWith(`{workspaceRoot}/${dir}`)) ||
      !DRIVER_ROOTS.some((root) => p.startsWith(`{workspaceRoot}/${root}`)),
  );

// The cache inputs of one device test target, and whether its key follows patchkit (`patchkitLive`).
// `opts`: `testPaths` (workspace paths) replaces the test files of the project; `own` replaces its own files; `siblingTests` lists the other test files of the project (names relative to its root), which a project-wide set leaves out (the own test file stays in); `narrow` selects the narrow input set; `moduleId` is the project's module id (its pack is loaded when
// `uploadable`); `subjects` are the projects a test-only project tests; `services` is the set of service leaves
// (`serviceLeaves`): a narrow key follows the `.dks` pack of those, the `.dkm` pack of every other leaf.
export const deviceInputs = (
  root,
  tests,
  recs,
  imageInput,
  importInputs,
  pythonInputs,
  uploadable = false,
  opts = {},
) => {
  // The test files and the setup file with everything they import.
  const imports = importInputs([...(opts.testPaths ?? tests.map((test) => join(root, test))), VITEST_SETUP]);
  // The `.py` tools a record lists in `sources` seed the Python input walk.
  const seeds = [
    ...new Set(
      recs.flatMap((rec) =>
        (rec.sources ?? [])
          .map((s) => s.replace('{workspaceRoot}/', ''))
          .filter((s) => s.startsWith('tools/') && s.endsWith('.py'))
          .map((s) =>
            s
              .slice(0, -3)
              .replace(/\/__init__$/, '')
              .split('/')
              .join('.'),
          ),
      ),
    ),
  ];
  // A test that runs patchkit for its own sake (or patches with explicit fixture modules) depends on the patchkit code, not only on
  // the image bytes: its key follows patchkit.
  const patchkitCompiles = recs.some((rec) => rec.patchModules?.length);
  const patchkitLive = opts.patchkitLive || imports.some((file) => PATCHKIT_LIVE.includes(file)) || patchkitCompiles;
  const placesPacks = !opts.narrow || declaredArtifacts(recs, uploadable, opts).includes('pack:') || patchkitCompiles;
  const patchkitWasm =
    imports.some((file) => PATCHKIT_WASM_USERS.includes(file)) ||
    (placesPacks && imports.some((file) => PATCHKIT_WASM_DECODER.includes(file)));
  // the files the records name in `sources`; driver files named there follow the same rule as the imports
  const sources = [...new Set(recs.flatMap((rec) => (rec.sources ?? []).map((s) => `{workspaceRoot}/${s}`)))];
  const driverless = opts.merge || opts.narrow;
  const own = driverless ? (opts.own ?? ownFiles(root, opts.base)) : null;
  const wideProject = !driverless || own.length > 0;
  // a test whose closure imports the card cache hashes the plusdrive binary and the builder sources into every card key
  const cardCache = imports.includes(CARD_CACHE_USER);
  const needsPlusdrive = cardCache && opts.narrow && !recs.some((r) => r.plusdrive);
  const inputs = [
    ...(cardCache ? cardBuilderSources(opts.base) : []),
    // card-cache.ts names a card by a hash of devices/*.toml and the acceptance ports (`toolIdentity`): the key holds the same files, from
    // the same function
    ...(cardCache ? [{ [CARD_PORTS]: opts.base }] : []),
    ...(needsPlusdrive ? outputFiles([PLUSDRIVE_FILE]) : []),
    // the protocol and log layout files a driverless key keeps whether or not the closure reaches them by name (a barrel loads them all)
    ...(driverless
      ? [...DRIVER_SUBJECT_FILES, ...DRIVER_SUBJECT_DIRS.map((dir) => `${dir}**/*`)].map(workspaceFile)
      : []),
    ...(patchkitWasm ? [{ dependentTasksOutputFiles: 'apps/web/public/patchkit.wasm', transitive: true }] : []),
    // a test that reads the precomputed `needs` of committed packs keys on that file's content
    ...(imports.includes(PACK_NEEDS) ? outputFiles(['dist/bytes/pack-verdicts.json']) : []),
    ...(imports.includes(SYSTEM_PACKAGE_USER) ? outputFiles([SYSTEM_PACKAGE_FILE]) : []),
    ...(opts.narrow ? (patchkitLive ? outputFiles([PATCHKIT_TEST_KEY]) : [PATCHKIT_IF_NO_IMAGES]) : []),
    ...(opts.narrow
      ? [
          ...DEVICE_COMMON,
          // device and port data (and, for a patchkit-live test, the core manifests patchkit reads)
          ...sharedReads(imports, patchkitLive, !patchkitLive, seeds.length > 0),
          // a half reads the files of its own device; a test that loads the whole registry (node.ts) reads them all
          ...(imports?.includes(NODE_REGISTRY) ? [] : [OTHER_DEVICE_FILES]),
          OTHER_DEVICE_PORTS,
          ...TEST_READS,
          // the packs the test loads, not every pack output
          // (the own module, the records' modules and their alias packs)
          ...packOutputs(declaredPackIds(recs, uploadable, opts), opts.services),
          // the daemon key of the half and its image bytes: a patchkit-live test follows the patchkit key and keeps the device's whole image hashes; any other
          // holds the digests of the device files and of the patch sets its record declares (`patchSets`)
          ...outputFiles(patchkitLive ? MERGE_BYTES : narrowBytes(recs)),
          // the port files that go on the card with a service (the fixture service takes the port file of the test image)
          ...(declaresPorts(recs, opts)
            ? [
                { dependentTasksOutputFiles: 'dist/ports/{device}-*.dkport', transitive: true },
                { dependentTasksOutputFiles: 'dist/ports-test/{device}-*.dkport', transitive: true },
              ]
            : []),
          // tools the test runs directly
          ...(recs.some((r) => r.plusdrive)
            ? [{ dependentTasksOutputFiles: 'dist/plusdrive/plusdrive', transitive: true }]
            : []),
          ...(recs.some((r) => r.dksampleWasm)
            ? [{ dependentTasksOutputFiles: 'apps/web/public/dksample.wasm', transitive: true }]
            : []),
          ...(recs.some((r) => r.dkprofWasm)
            ? [{ dependentTasksOutputFiles: 'apps/web/public/dkprof.wasm', transitive: true }]
            : []),
          // the subject module of a test-only project: its files that are not built, and the bytes it builds to (the image
          // hashes above, or its pack)
          ...(opts.subjects ?? []).map((id) => {
            const subject = opts.subjectRoots?.[id];
            const production = { input: BUILD_SOURCES, projects: [id] };
            if (!subject) return production;
            const files = subjectInputs(subject.root, opts.base, root);
            const pack = subject.pack ? packOutputs([id], opts.services) : [];
            // `forDevice` picks per half: a half whose image holds the subject follows the image hashes; the others follow the
            // pack, or the subject's production files when it has none
            return {
              [IMAGE_SUBJECT]: {
                devices: subject.devices,
                inImage: [...files, ...pack],
                built: subject.pack ? [...files, ...pack] : [production],
              },
            };
          }),
          // fixture image modules that a record names are chosen by the test itself
          ...(recs.some((r) => r.patchModules?.length)
            ? [{ input: BUILD_SOURCES, projects: [...new Set(recs.flatMap((r) => r.patchModules ?? []))] }]
            : []),
        ]
      : [
          // merge key: the image bytes and the daemon key instead of the binaries
          ...(opts.merge ? mergeDeviceInputs(imports, patchkitLive, seeds.length > 0) : DEVICE_INPUTS),
          // an explicit fixture image is built from the sources of its modules at run time
          ...(imageInput ? [imageInput] : []),
        ]),
    // a full key holds the module itself (its files without tests/ and docs, and without the directories its objects are built
    // from); a merge or narrow key holds the test's own files and setup (`ownFiles`): the objects reach the run through the
    // pack outputs and the image hashes, no other source file is an input
    ...(driverless
      ? (opts.own ?? ownFiles(root, opts.base))
      : [BUILD_SOURCES, ...builtSourceExclusions(root, opts.base)]),
    ...(driverless ? withoutDriver(imports) : imports),
    // a record that compiles at run time (`compiles`) keeps the SDK and the toolchain in every key, the narrow one included
    ...(recs.some((rec) => rec.compiles) || (!opts.narrow && (patchkitCompiles || seeds.length)) ? COMPILE_INPUTS : []),
    ...(driverless ? withoutDriver(sources) : sources),
    ...(driverless ? driverSubjectsOf(recs, opts.base).map(workspaceFile) : []),
    ...(seeds.length ? pythonInputs(seeds) : []),
    // `siblingTests`: the target of one test file leaves the other test files of the project out of a project-wide set
    ...(opts.siblingTests?.length && wideProject ? opts.siblingTests.map((t) => `!{workspaceRoot}/${root}/${t}`) : []),
  ];
  return { inputs, patchkitLive, patchkitWasm, needsPlusdrive };
};
