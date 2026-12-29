// Nx plugin: one project per Cargo workspace member (read from Cargo.toml files, cargo is not run).
// Edges: path dependencies between members, in every dependency table.
// rust-tests is cached for HERMETIC crates (direct cargo nextest into dist/cargo-tests); the others run
// through tools/nx/rust-env.mjs uncached.
import { CACHED_INTEGRATION, cachedIntegration } from './cached-integration.mjs';
import { existsSync, readFileSync } from 'node:fs';
import { join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DependencyType } from '@nx/devkit';
import {
  BUILD_DEP_OUTPUTS,
  BUILD_SOURCES,
  NOT_BUILD_INPUTS,
  PATCHKIT_KEY_FILES,
  buildSourcesInput,
} from './not-build-inputs.mjs';
import { deviceImageTargets } from './device-image-targets.mjs';
import { RUST_PIN } from './toolchain-pins.mjs';
import { workspaceMembers } from './cargo-members.mjs';
import { serviceCrates } from './service-crates.mjs';
import { read } from './toml.mjs';
import { MANIFESTS, ownClippyProjects } from './own-clippy.mjs';
import { graphNodes, once } from './graph-build.mjs';
import { modulesDeclaring } from './module-manifests.mjs';
import { hasRustTests } from './test-source.mjs';
import { WASM_CORE, WASM_DKPROF_GROUP, WASM_PATCHKIT_GROUP, wasmPackage } from './wasm-crates.mjs';

// The packs whose `needs` verdict tests read from dist/bytes/pack-verdicts.json (one list: tests/regression/runtime/needs-packs.json).
const NEEDS_PACKS = JSON.parse(
  readFileSync(new URL('../../tests/regression/runtime/needs-packs.json', import.meta.url), 'utf8'),
).modules;

const KINDS = ['dependencies', 'dev-dependencies', 'build-dependencies'];

// The host plumbing of the daemon is the digi-control crate: digi-engine (the guest) does not depend on it, and the guest key
// (tools/nx/emud-key.mjs `guestKeyOf`) follows only what the engine reaches. The `daemons` target leaves the crate out of its inputs,
// so a control-only edit does not select the device tests that follow its key files. Its task never caches (every run takes the binary from
// the store by content), so the omission cannot serve a stale binary. `emud-key.mjs` `engineAudit` fails a build in which the engine reads
// a file below it.
export const DAEMON_PLUMBING = ['!{workspaceRoot}/packages/emulator/control/**/*'];

// Files no build reads: test sources, Markdown and the Nx project files (tools/nx/not-build-inputs.mjs). A `project.json` edit changes
// the task's own hash, never a binary. Without this exclusion an edit of a test file or a README selects every suite that consumes a build.
// emud-key.mjs (`isNotBuildInput`) leaves the same files out of the daemon key.
export const NOT_COMPILED = NOT_BUILD_INPUTS;

// What a build of the patchkit library crates reads outside the crates: patchkit and patchkit-tools link the same libraries.
// The test-source rule is compiled into patchkit (include_str!) and read by the key script.
const PATCHKIT_BUILD_INPUTS = [
  BUILD_SOURCES,
  `^${BUILD_SOURCES}`,
  '{workspaceRoot}/config/test-source-patterns.json',
  '{workspaceRoot}/tools/nx/test-source.mjs',
  '{workspaceRoot}/sdk/proto/**/*', // wasm.rs: `include_str!` of dk/options.proto
  // coldfire's build.rs `include!`s the kernels.rs of CF_NATIVE_DIR (untracked, firmware-derived): the variable and the file's bytes
  '{workspaceRoot}/tools/nx/firmware-hash.mjs',
  { env: 'CF_NATIVE_DIR' },
  { runtime: 'node tools/nx/firmware-hash.mjs --cf-native' },
  ...NOT_COMPILED,
];

// CLI builds into dist/ (gitignored). Copy then rename: a running process keeps the old file.
const CLI = {
  patchkit: {
    build: 'cargo build -p patchkit --release --offline --target-dir dist/cargo',
    bin: 'patchkit',
    dir: 'patchkit',
    key: 'node tools/nx/patchkit-key.mjs', // dist/bytes/patchkit-test-<device>.key, the key of live device tests
    // Cached: the inputs are everything the build reads (the crate, its path dependencies, COMPILE_SOURCE and the toolchain), and a hit
    // restores the binary and the key files. Without it every gate run in every worktree rebuilt the binary.
    cache: true,
    inputs: PATCHKIT_BUILD_INPUTS,
  },
  // The host commands that shape no device byte (docs/plans/narrow-device-deps.md). No key file: a device test that runs it follows the binary.
  'patchkit-tools': {
    build: 'cargo build -p patchkit-tools --bin patchkit-tools --release --offline --target-dir dist/cargo',
    bin: 'patchkit-tools',
    dir: 'patchkit-tools',
    cache: true,
    inputs: PATCHKIT_BUILD_INPUTS,
  },
  'plusdrive-format': {
    build: 'cargo build -p plusdrive-format --bin plusdrive --release --locked --offline --target-dir dist/cargo',
    bin: 'plusdrive',
    dir: 'plusdrive',
    inputs: [BUILD_SOURCES, `^${BUILD_SOURCES}`, ...NOT_COMPILED],
  },
};
// The build of a CLI compiles the normal and build dependencies of its crates, never their dev-dependencies (test-support crates):
// `^default` would add those, so the inputs name the closure of the other two kinds.
// Cargo runs no npm package: without an `externalDependencies` entry Nx hashes every external dependency, and any npm bump re-keys the target.
const NO_NPM = { externalDependencies: [] };
// A target that runs tools/nx/rust-env.mjs also hashes smol-toml, which that script imports.
const RUST_ENV_NPM = { externalDependencies: ['smol-toml'] };
// The slice of Cargo.lock and of the root manifest that the packages see (tools/nx/cargo-lock-slice.mjs): a lock or manifest change that reaches no crate of
// their closure selects nothing. Replaces the whole Cargo.toml and Cargo.lock as inputs.
export const lockSlice = (...dirs) => ({ runtime: `node tools/nx/cargo-lock-slice.mjs --dir ${dirs.join(' ')}` });
const BUILT_KINDS = ['dependencies', 'build-dependencies'];
const builtInputs = (workspaceRoot, crateRoot, inputs) => [
  ...(inputs ?? [BUILD_SOURCES, `^${BUILD_SOURCES}`, ...NOT_COMPILED]).map((i) =>
    i === `^${BUILD_SOURCES}`
      ? { input: BUILD_SOURCES, projects: pathDepNames(workspaceRoot, crateRoot, new Set(), BUILT_KINDS) }
      : i,
  ),
  NO_NPM,
];
const cliTarget = ({ build, bin, dir, key, inputs, cache = false }) => ({
  executor: 'nx:run-commands',
  cache,
  ...(inputs && { inputs }),
  parallelism: true, // cargo locks dist/cargo itself and the install step is cp+mv, so it may run beside other tasks
  outputs: [`{workspaceRoot}/dist/${dir}/${bin}`, ...(key ? [`{workspaceRoot}/${PATCHKIT_KEY_FILES}`] : [])],
  options: {
    commands: [
      build,
      `mkdir -p dist/${dir} && cp dist/cargo/release/${bin} dist/${dir}/${bin}.tmp.$$ && mv -f dist/${dir}/${bin}.tmp.$$ dist/${dir}/${bin}`,
      ...(key ? [key] : []),
    ],
    parallel: false,
    cwd: '.',
  },
});

// Extra targets of named crates.
const CRATE_TARGETS = {
  'sharc-rig': {
    build: {
      executor: 'nx:run-commands',
      cache: false, // cargo decides; the hash file it writes is the cache key of the tasks that run the rig
      parallelism: true,
      description:
        'Builds the SHARC-only rig against the shared generated core into dist/bin/sharc-rig and writes dist/bytes/sharc-rig.sha256 (tools/nx/sharc-rig-bin.mjs).',
      inputs: [
        'source',
        '^production',
        lockSlice('packages/sharc-rig'),
        '{workspaceRoot}/tools/nx/sharc-rig-bin.mjs',
        '{workspaceRoot}/tools/nx/rust-env.mjs',
        '{workspaceRoot}/out/native/shared-core/gen/CORE_FINGERPRINT',
      ],
      outputs: ['{workspaceRoot}/dist/bin/sharc-rig', '{workspaceRoot}/dist/bytes/sharc-rig.sha256'],
      options: { command: 'node tools/nx/sharc-rig-bin.mjs', cwd: '.' },
    },
  },
  patchkit: {
    'pack-verdicts': {
      executor: 'nx:run-commands',
      cache: false, // under a second: the file it writes is part of the key of the device tasks that read it
      parallelism: true,
      description:
        'Writes dist/bytes/pack-verdicts.json: the `patchkit needs` verdict of each pack in tests/regression/runtime/needs-packs.json.',
      inputs: [
        '{workspaceRoot}/tools/nx/pack-verdicts.mjs',
        '{workspaceRoot}/tests/regression/runtime/needs-packs.json',
        BUILD_DEP_OUTPUTS,
      ],
      dependsOn: ['cli', ...NEEDS_PACKS.map((id) => `${id}:pack`)],
      outputs: ['{workspaceRoot}/dist/bytes/pack-verdicts.json'],
      options: { command: 'node tools/nx/pack-verdicts.mjs', cwd: '.' },
    },
    ...deviceImageTargets(),
    'device-profiles': {
      executor: 'nx:run-commands',
      cache: false, // under a second: the files it writes are part of the key of every device task
      parallelism: true,
      description:
        "Writes dist/bytes/images-<stem>-profile.sha256 for every device file: the digest of each table of devices/<stem>.toml but its patch sets. No image is built, so a device task reads the profile of every device without waiting for another device's images.",
      inputs: [
        '{workspaceRoot}/tools/nx/device-profiles.mjs',
        '{workspaceRoot}/tools/nx/device-tables.mjs',
        '{workspaceRoot}/tools/nx/device-files.mjs',
        '{workspaceRoot}/tools/nx/graph-build.mjs',
        '{workspaceRoot}/devices/*.toml',
        { externalDependencies: ['smol-toml'] },
      ],
      outputs: ['{workspaceRoot}/dist/bytes/images-*-profile.sha256'],
      options: { command: 'node tools/nx/device-profiles.mjs', cwd: '.' },
    },
  },
  dkprof: {
    wasm: {
      executor: 'nx:run-commands',
      cache: false,
      description: 'Builds the dkprof wasm that wb (profile, addrmap and module commands) loads.',
      outputs: ['{workspaceRoot}/apps/web/public/dkprof.wasm'],
      options: { command: 'node tools/nx/wasm.mjs --dkprof-only', cwd: '.' },
    },
  },
  dksample: {
    wasm: {
      executor: 'nx:run-commands',
      cache: false,
      description: 'Builds the dksample wasm that sample device tests load.',
      outputs: ['{workspaceRoot}/apps/web/public/dksample.wasm'],
      options: { command: 'node tools/nx/wasm.mjs --dksample-only', cwd: '.' },
    },
  },
};

// The sources the daemon is built from (SOURCE_GLOBS of tools/nx/emud-key.mjs, without the Python tools that run the build).
// The store keys the binary by content; these inputs make a source edit select the task, and so every task that consumes the binary.
// This is the one hand list, for the `daemons` target, whose key (emud-key.mjs SOURCE_GLOBS) hashes the same files: change both
// together. `daemon-nodsp` uses it too, with DAEMON_NODSP_EXTRA for the files outside the crates (checked against the files cargo read,
// `node tools/nx/cargo-depfiles.mjs`).
const DAEMON_BUILD_SOURCES = [
  lockSlice('packages/emulator/control'),
  '{workspaceRoot}/rust-toolchain*',
  '{workspaceRoot}/.cargo/**/*',
  '{workspaceRoot}/packages/emulator/**/*',
  // The emulator guide is developer documentation and is never read by the daemon build.
  '!{workspaceRoot}/packages/emulator/README.md',
  '{workspaceRoot}/packages/dkaddrmap/**/*',
  '{workspaceRoot}/packages/dkports/**/*',
  '{workspaceRoot}/packages/dkpatchrecord/**/*',
  '{workspaceRoot}/packages/dksharc/**/*',
  '{workspaceRoot}/packages/chain/**/*',
  '{workspaceRoot}/packages/dkheader/**/*',
  '{workspaceRoot}/packages/module-tables/**/*',
  '{workspaceRoot}/packages/dkdecl/**/*',
  '{workspaceRoot}/packages/dksample/**/*',
  '{workspaceRoot}/packages/dkupload/**/*',
  ...['firmware', 'object', 'contract', 'build', 'module', 'apply'].map(
    (c) => `{workspaceRoot}/packages/patchkit-${c}/**/*`,
  ),
  ...NOT_COMPILED,
  '{workspaceRoot}/runtime/core/abi/{Cargo.toml,src/**/*}',
  '{workspaceRoot}/runtime/core/fit/{Cargo.toml,build.rs,src/**/*}',
  '{workspaceRoot}/runtime/core/menu-list/{Cargo.toml,src/**/*}',
  '{workspaceRoot}/runtime/core/sdk/{Cargo.toml,build.rs,src/**/*}',
  '{workspaceRoot}/devices/**/*',
  '{workspaceRoot}/ports/*-*/**/*.toml',
  '{workspaceRoot}/ports/fw/**/*',
  '{workspaceRoot}/tests/scenarios/*.json', // read by include_str! in the emulator crates
  '{workspaceRoot}/sdk/decl/**/*.toml',
  '{workspaceRoot}/sdk/proto/**/*', // patchkit's wasm.rs `include_str!` of dk/options.proto
  '{workspaceRoot}/runtime/core/abi.toml',
  '{workspaceRoot}/tools/patchkit/toolchain/**/*',
  '{workspaceRoot}/tools/sharc_dev/sharc_core/seed_tables.py',
  '{workspaceRoot}/config/test-source-patterns.json',
];

// Files outside the crates that the digi-emud build reads (include_str!, build scripts) and what runs it. The crate files come from the
// project graph (path dependencies of digi-control).
export const DAEMON_NODSP_EXTRA = [
  '{workspaceRoot}/rust-toolchain*',
  '{workspaceRoot}/.cargo/**/*',
  '{workspaceRoot}/tools/nx/toolchain-pins.mjs',
  '{workspaceRoot}/tools/nx/rust-env.mjs',
  '{workspaceRoot}/devices/**/*',
  '{workspaceRoot}/ports/*-*/**/*.toml',
  '{workspaceRoot}/ports/fw/**/*',
  '{workspaceRoot}/sdk/decl/**/*.toml',
  '{workspaceRoot}/sdk/proto/**/*', // patchkit's wasm.rs `include_str!` of dk/options.proto (digi-emud links patchkit)
  '{workspaceRoot}/runtime/core/abi.toml',
  '{workspaceRoot}/config/test-source-patterns.json',
  '{workspaceRoot}/tools/patchkit/toolchain/**/*',
  '{workspaceRoot}/tests/scenarios/*.json', // read by include_str! in the emulator crates
];

// Gate helper targets. They build under dist/ or out/native; out/ is never an Nx output.
const GATE = {
  'digi-control': {
    daemons: {
      executor: 'nx:run-commands',
      cache: false,
      parallelism: true, // no gate task is exclusive; an exclusive task scheduled mid-run makes Nx wait for every running task
      outputs: [
        '{workspaceRoot}/dist/daemons.json',
        '{workspaceRoot}/dist/bytes/daemon-test.key',
        '{workspaceRoot}/dist/bytes/daemon-test-*.key',
        '{workspaceRoot}/dist/bytes/daemon-guest-*.key',
        '{workspaceRoot}/dist/bytes/daemon-build-*.key',
      ],
      inputs: [
        ...DAEMON_BUILD_SOURCES,
        ...DAEMON_PLUMBING,
        '{workspaceRoot}/tools/nx/emud-key.mjs',
        '{workspaceRoot}/tools/devtools/emud_key.py',
        '{workspaceRoot}/tools/devtools/verify_build.py',
        '{workspaceRoot}/tools/devtools/stablebin.py',
        '{workspaceRoot}/tools/devtools/store.py',
        '{workspaceRoot}/tools/nx/core-key.mjs',
        '{workspaceRoot}/tools/devtools/core_store.py',
        '{workspaceRoot}/tools/emulator/digi_env.py',
        '{workspaceRoot}/tools/emulator/native_pgo.py',
        '{workspaceRoot}/tools/devtools/wb_pgo.py',
        '{workspaceRoot}/tools/emulator/native_target.py',
        '{workspaceRoot}/tools/emulator/native_emu.py',
      ],
      options: {
        commands: [
          'mkdir -p dist',
          'CARGO_BUILD_JOBS=$(node tools/nx/cargo-jobs.mjs) uv run python -m tools.devtools.verify_build daemons --env-out dist/daemons.json',
        ],
        parallel: false,
        cwd: '.',
      },
    },
    'daemon-nodsp': {
      executor: 'nx:run-commands',
      cache: false, // like `daemons`: cargo decides (incremental), and the inputs leave plumbing out so a plumbing edit does not select the device tests
      parallelism: true,
      description:
        'Builds digi-emud without a SHARC core (the daemon of the devices with `[capabilities] dsp = "none"`, which boot cold) into dist/bin/digi-emud-nodsp: the binary the daemons target builds for them.',
      inputs: [
        ...DAEMON_BUILD_SOURCES,
        ...DAEMON_PLUMBING,
        RUST_ENV_NPM,
        ...DAEMON_NODSP_EXTRA,
        RUST_PIN,
        '{workspaceRoot}/tools/nx/emud-key.mjs',
      ],
      // the binary and its keys. daemon-nodsp.sha256 is the key of the device tests of the no-DSP device runs (device-test-keys.mjs, instead of
      // daemon-test-<device>.key): the guest key.
      outputs: ['{workspaceRoot}/dist/bin/digi-emud-nodsp', '{workspaceRoot}/dist/bytes/daemon-nodsp.sha256'],
      options: {
        commands: [
          // the no-core target dir and the cf-profile variant of the daemon (every workbench daemon has the run-time ColdFire profile)
          'CARGO_BUILD_JOBS=$(node tools/nx/cargo-jobs.mjs) node tools/nx/rust-env.mjs --variant cfprof -- cargo build --release --locked --manifest-path packages/emulator/control/Cargo.toml --bin digi-emud --features cf-profile',
          `mkdir -p dist/bin && node tools/nx/rust-env.mjs --variant cfprof -- sh -c 'cp "$CARGO_TARGET_DIR/release/digi-emud" dist/bin/digi-emud-nodsp.tmp.$$ && mv -f dist/bin/digi-emud-nodsp.tmp.$$ dist/bin/digi-emud-nodsp'`,
          // the key comes from the files the build read (its dep-info), see tools/nx/emud-key.mjs `nodsp-key`
          `mkdir -p dist/bytes && node tools/nx/rust-env.mjs --variant cfprof -- sh -c 'node tools/nx/emud-key.mjs nodsp-key --depfile "$CARGO_TARGET_DIR/release/digi-emud.d" --target-dir "$CARGO_TARGET_DIR" --out dist/bytes/daemon-nodsp.sha256'`,
        ],
        parallel: false,
        cwd: '.',
      },
    },
  },
  'digi-coupled': {
    build: {
      executor: 'nx:run-commands',
      cache: false,
      inputs: [BUILD_SOURCES, `^${BUILD_SOURCES}`, ...NOT_COMPILED],
      parallelism: true, // cargo jobs are capped by CARGO_BUILD_JOBS so it can build beside device tests
      // dist/coupled-dn2.json holds the sha256 of the built binary: the cache key of the targets that run it.
      outputs: ['{workspaceRoot}/dist/coupled-dn2.json'],
      options: {
        command:
          'CARGO_BUILD_JOBS=$(node tools/nx/cargo-jobs.mjs) uv run python -m tools.emulator.coupled build --id-out dist/coupled-dn2.json',
        cwd: '.',
      },
    },
    'build-dt2': {
      executor: 'nx:run-commands',
      cache: false,
      inputs: [BUILD_SOURCES, `^${BUILD_SOURCES}`, ...NOT_COMPILED],
      parallelism: true,
      outputs: ['{workspaceRoot}/dist/coupled-dt2.json'],
      options: {
        command:
          'CARGO_BUILD_JOBS=$(node tools/nx/cargo-jobs.mjs) uv run python -m tools.emulator.coupled build --device dt2 --id-out dist/coupled-dt2.json',
        cwd: '.',
      },
    },
  },
};

// Crates without tests; no rust-tests target.
const NO_TESTS = new Set([
  'sharc-stats',
  'sharc-gen',
  'dkfw',
  'sharc-fast-cl',
  'bootstrap-emu',
  'digiemu-desktop',
  'digi-wasm-core',
  'dynlib',
  'sharc-core-lib',
  'dk-service-rules',
  'dk-service-declarations',
  'patchkit-src-id',
  'patchkit-wasm',
  'dkstories', // its checks are the story goldens (test-host)
  'dkrt-focus-host', // a test host: its users' tests are its tests
  'dkrt-ui-views', // its tests are host/tests/views.rs of dkui-host, which runs the pool through the C harness
  'script-vm-wasm', // the contract runs its binary (packages/script-lang/tests/script-vm.wasm.test.ts)
]);

// The shared fixtures (`tests/fixtures/modules`) whose `init` the contract suite of a service crate mirrors with a call list (`tests/contract.rs`): a change of a
// fixture selects the crate's tests, so the call list is read against it.
const fixture = (name) => [
  `{workspaceRoot}/tests/fixtures/modules/${name}/module.toml`,
  `{workspaceRoot}/tests/fixtures/modules/${name}/src/**/*`,
  `{workspaceRoot}/tests/fixtures/modules/${name}/build/gen/module_ids.h`,
];
const FIXTURE_SOURCE = {
  'dkrt-svc-lfo': fixture('lfo-shape'),
  'dkrt-svc-fx': [...fixture('dyn-fx-gain'), ...fixture('dyn-fx-gain-b')],
  'dkrt-svc-machines': fixture('sine'),
  'dkrt-svc-shortcuts': fixture('shortcut-demo'),
};

// The variables a build.rs with the `cc` crate watches, for the hosts we build on.
const CC_HOSTS = [
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'x86_64-unknown-linux-gnu',
  'aarch64-unknown-linux-gnu',
];
const CC_ENV = [
  ...['AR', 'ARFLAGS', 'CC', 'CFLAGS'].flatMap((v) => [
    v,
    ...CC_HOSTS.flatMap((t) => [`${v}_${t}`, `${v}_${t.replaceAll('-', '_')}`]),
  ]),
  ...['AR', 'ARFLAGS', 'CC', 'CFLAGS'].map((v) => `HOST_${v}`),
  'CRATE_CC_NO_DEFAULTS',
  'CC_ENABLE_DEBUG_OUTPUT',
  'CC_FORCE_DISABLE',
  'MACOSX_DEPLOYMENT_TARGET',
].map((env) => ({ env }));

// The files a crate under services/ reads besides its own sources and dependencies; a crate with none has no line.
const SERVICE_READS = {
  // Read no firmware, generated core or out/ data (checked with firmware/, out/ and dist/ absent). The extra inputs are the files
  // compiled in or read at run time outside the crate.
  'dkrt-svc-project': ['{workspaceRoot}/runtime/core/vectors/dkp-vectors.json'],
  'dkrt-svc-machines': [
    ...FIXTURE_SOURCE['dkrt-svc-machines'],
    '{workspaceRoot}/tests/fixtures/modules/native-page/src/frame-layout.h',
    '{workspaceRoot}/tests/fixtures/records/lowered.golden',
    '{workspaceRoot}/sdk/tests/canvas/*', // canvas conformance: the case table and the contract text, `#[path]` and `include_str!`
    '{workspaceRoot}/sdk/include/dk/platform/input_event.h', // input_event tests: the header against the Rust layout
  ],
  'dkrt-svc-fx': [...FIXTURE_SOURCE['dkrt-svc-fx'], '{workspaceRoot}/tests/fixtures/records/lowered.golden'],
  'dkrt-svc-lfo': FIXTURE_SOURCE['dkrt-svc-lfo'],
  'dkrt-svc-shortcuts': FIXTURE_SOURCE['dkrt-svc-shortcuts'],
  // the surface the host contract stands for: an edit to its declaration runs it
  'dkrt-svc-sequencer': [
    // every import file: a new call has a file of its own, named by the call, and its service is inside it
    '{workspaceRoot}/sdk/decl/imports/*.toml',
    '{workspaceRoot}/sdk/decl/services/sequencer.toml',
  ],
  'dkrt-svc-bitmap': ['{workspaceRoot}/sdk/tests/glyph/frame-at.golden'], // `include_bytes!`
};
const REPO = fileURLToPath(new URL('../..', import.meta.url));

// Crates whose tests read no firmware, generated core or out/ data; their rust-tests are cached.
// Extra inputs are files compiled in (include_str!). Check with `node tools/nx/cargo-depfiles.mjs` after a run.
export const HERMETIC = {
  coldfire: [{ env: 'CF_NATIVE_DIR' }], // build.rs: a developer's kernels directory
  periph: [
    '{workspaceRoot}/runtime/platform/sample-pool/src/cf/pool_wire.h', // sample_pool_ack tests: `include_str!`, the Rust constants against the C ones
    '{workspaceRoot}/runtime/platform/sample-pool/src/cf/pool_alloc.h',
  ],
  'emmc-card': [],
  dkaddrmap: [],
  dkports: [],
  'script-vm': [],
  dkpatchrecord: [],
  dkprof: [],
  dkheader: [],
  'module-tables': [],
  dkdecl: ['{workspaceRoot}/sdk/decl/**/*.toml', '{workspaceRoot}/sdk/proto/**/*.proto'], // build.rs embeds both
  dkchain: ['{workspaceRoot}/devices/*.toml'],
  dksharc: [],
  'dkrt-sdk': ['{workspaceRoot}/runtime/core/vectors/settings-vectors.json'],
  'dkrt-fit': [],
  'dkrt-lifecycle': [],
  'dkrt-parameters': [],
  'dkrt-menu-list': [
    '{workspaceRoot}/runtime/apps/digikit-menu/src/dkm_{apply,browser,pages,row,scan}.h',
    '{workspaceRoot}/runtime/core/include/dkrt.h',
  ], // tests compare the headers' numbers
  'dkrt-tables': [],
  'dkrt-service-suite': [],
  'device-profile': ['{workspaceRoot}/devices/*.toml'],
  dkupload: [],
  dksample: [],
  machine: [],
  'sharc-rt': [],
  dkmidi: [],
  dkbulk: [],
  'dkrt-abi': [
    // playhead tests: `include_str!`, the Rust constants against the C and DSP ones
    '{workspaceRoot}/sdk/include/dk/host/playhead.h',
    '{workspaceRoot}/sdk/dsp/contract/dk_playhead.inc',
    '{workspaceRoot}/runtime/platform/dsp-link/src/dsp/dsp-link.inc',
    '{workspaceRoot}/runtime/platform/peer-audio/src/wire.h',
  ],
  'dkrt-link': [],
  'dkrt-svc-rt': [],
  // every crate under services/
  ...Object.fromEntries(serviceCrates(REPO).map((name) => [name, SERVICE_READS[name] ?? []])),
  'dkrt-test-support': CC_ENV,
  // build.rs compiles tests/c/*.c against these headers and sources.
  'dkui-host': [
    '{workspaceRoot}/sdk/include/**/*',
    '{workspaceRoot}/sdk/src/**/*',
    '{workspaceRoot}/runtime/core/include/**/*',
    '{workspaceRoot}/runtime/platform/ui/{include,src}/**/*',
    '{workspaceRoot}/ports/bindings/include/**/*',
    '{workspaceRoot}/sdk/tests/canvas/*', // canvas_conformance: the case table and the contract text, `include_str!`
    ...CC_ENV,
  ],
  // build.rs compiles the menu's C (tests/c/menu_fake.c includes src/*.c); what dkui-host reads comes with that dependency.
  'dkmenu-host': [
    '{workspaceRoot}/runtime/apps/digikit-menu/src/**/*',
    '{workspaceRoot}/runtime/apps/ui-components/{src,focus}/**/*',
    '{workspaceRoot}/runtime/core/include/**/*',
    '{workspaceRoot}/runtime/platform/ui/include/**/*',
    // the fake's C (tests/c) is a test source, so the dependency's production files do not hold it
    '{workspaceRoot}/runtime/platform/ui/host/tests/c/**/*',
    '{workspaceRoot}/sdk/include/**/*',
    ...CC_ENV,
  ],
  'sharc-fast-wasm': [],
  dkaudio: [],
  // Pass with firmware/, out/ and dist/ absent (the ignored tests are the ones that read them).
  'dkrt-table-fakes': [],
  'dkrt-svc-local-count': [],
  'plusdrive-format': [],
  'dsp-fixture': [],
  'live-audio': [],
  // The HTML report embeds the theme, the style and the player.
  'dsp-quality': [
    '{workspaceRoot}/packages/workbench-core/ui/styles/themes/digikit.css',
    '{workspaceRoot}/packages/workbench-core/ui/styles/palettes/lavender.css',
    '{workspaceRoot}/packages/sharc-rig-kit/src/quality-html.css',
    '{workspaceRoot}/packages/sharc-rig-kit/src/quality-listen.js',
  ],
};

// Tests of a hermetic crate that read an artifact (firmware, out/ data): a nextest filter set per crate. `rust-tests` (cached, level
// `test`) runs the crate without them; `rust-tests-integration` (uncached, level `integration`) runs only them, and they fail when
// the artifact is missing.
export const ARTIFACT_TESTS = {
  coldfire: 'binary(native_kernels)', // out/sections
  periph: 'binary(replay_smoke)', // out/mmio-trace
  // `real_host`: dist/modules/st/sine.dkm (test/sine:pack) and a host build of the peer-audio MAIN sources; `packed_machines`: the packed file of every module with a machine table
  'dkrt-svc-machines': 'test(/::real_host::/) | binary(packed_machines)',
  'dkrt-svc-fx': 'binary(packed_effects)', // the packed file of every module with an effect table
  dkmidi: 'binary(virtual_port)', // the system's MIDI: a real virtual port (ignored, with its reason, where there is none)
};

// The packed modules an artifact test reads (the producing projects and their files): the test depends on the packs and holds the files as inputs, so
// it runs after them and a new pack selects it.
const ARTIFACT_PACKS = {
  'dkrt-svc-machines': (root) => ({
    projects: [...new Set(['test/sine', ...modulesDeclaring(root, 'machine')])],
    files: 'dist/modules/*/*.dkm',
  }),
  'dkrt-svc-fx': (root) => ({ projects: modulesDeclaring(root, 'effect'), files: 'dist/modules/*/*.dkm' }),
};

// The core objects a crate's unit tests read (the system package tests link the real runtime and package parts). They are not committed
// (docs/LAYOUT.md "The objects store"), so the tests run after `fetch-objects` of these modules, which takes them from the store; the
// task key then holds their bytes.
const LIB_TEST_OBJECTS = {
  'patchkit-tools': ['core/runtime', 'core/digikit-menu', 'core/ui-components', 'core/package-shared'],
};

// Cargo features a crate's `rust-tests` builds with, for test code that is gated on them (`#[cfg(all(test, feature = ...))]`, a `tests/*.rs` file
// with `#![cfg(feature = ...)]`). Without the feature that code is never compiled, so it can break unseen. `tools/nx/feature-gated-tests.mjs`
// (the `feature-gated-tests` lint check) fails for a gate no target builds. A feature of a crate in `HERMETIC` keeps the target cached; one of
// another crate is a feature of its uncached integration `rust-tests` (`sharc` links the native SHARC peer, `play` the audio output).
export const TEST_FEATURES = {
  machine: 'trace,cf-profile', // tests/late_dma.rs, peer_cpu.rs profile test
  'elektron-native-boot': 'diagnostic-profile,diagnostic-events', // telemetry.rs tests
  'digi-coupled': 'sharc,play', // src/tests.rs, lib.rs tests, audio_out/tests.rs
  'digi-control': 'sharc,cf-profile', // controller.rs and controller/profile tests, tests/job_cancel.rs
  'digi-engine': 'sharc', // load/patched_cold tests
};
const withFeatures = (name) => (TEST_FEATURES[name] ? ` --features ${TEST_FEATURES[name]}` : '');
/** The cargo arguments of a crate's cached tests: what `rust-tests` runs and what cargo-depfiles.mjs asks cargo about again. */
export const cachedTestArgs = (name) => {
  const lib = !(name in HERMETIC);
  const features = lib ? LIB_TESTS[name].features && ` --features ${LIB_TESTS[name].features}` : withFeatures(name);
  return `-p ${name}${lib ? ' --lib' : ''}${features ?? ''} --release --locked --offline --target-dir dist/cargo-tests`;
};

// Crates that link the generated SHARC core (`sharc-gen`): their cargo commands run with `--gen` (tools/nx/rust-env.mjs).
const EMBEDS_UI = new Set(['digiemu-desktop']);
export const LINKS_GEN = new Set(['sharc-native', 'sharc-rig']);

// The crates of the patchkit split (docs/plans/patchkit-split.md). Each reads the same files outside its folder, so they share one list.
const PATCHKIT_CRATES = [
  'patchkit-firmware',
  'patchkit-object',
  'patchkit-contract',
  'patchkit-build',
  'patchkit-module',
  'patchkit-apply',
  'patchkit-gen',
  'patchkit-wasm',
  'patchkit',
  'patchkit-tools',
];
const patchkitCrates = (entry) => Object.fromEntries(PATCHKIT_CRATES.map((c) => [c, entry(c)]));

// Files outside the crate embedded by patchkit's source, unit tests and build.rs.
const PATCHKIT_COMPILE_SOURCE = [
  '{workspaceRoot}/sdk/decl/**/*.toml',
  '{workspaceRoot}/sdk/proto/**/*', // wasm.rs `include_str!` of dk/options.proto; the build of a module with Workbench queries and generated.rs tests read it
  '{workspaceRoot}/runtime/core/abi.toml',
  '{workspaceRoot}/tests/fixtures/ping-vectors.json', // flash_rpc.rs: `include_str!` in its unit test
  '{workspaceRoot}/devices/*.toml',
  '{workspaceRoot}/devices/*.json', // cycle-factors.json: `include_str!`
  '{workspaceRoot}/ports/fw/interrupt.toml', // patchkit-firmware's build.rs embeds it
  '{workspaceRoot}/tools/patchkit/toolchain/pins.toml',
  '{workspaceRoot}/tools/patchkit/toolchain/m68k-cf-none-elf-a2.json',
  '{workspaceRoot}/tools/patchkit/pk_toolchains.py',
];
// What only the tools read: `store dump` is tested against the settings vectors of the runtime.
const TOOLS_COMPILE_SOURCE = ['{workspaceRoot}/runtime/core/vectors/settings-vectors.json'];
const compileSourceOf = (crate) =>
  crate === 'patchkit-tools' ? [...PATCHKIT_COMPILE_SOURCE, ...TOOLS_COMPILE_SOURCE] : PATCHKIT_COMPILE_SOURCE;
const COMPILE_SOURCE = patchkitCrates(compileSourceOf);

// Crates whose library unit tests are cached while their integration tests (`tests/*.rs`, the binary's tests) stay uncached.
// Unit tests of patchkit read the module library, ports, devices and the toolchain pins at run time; those files are inputs
// besides what cargo compiles in (the list is also an input of the integration tests, which select on the same files). They read no firmware and no `out/` data
// (checked with both absent); `DIGI_REQUIRE_TOOLCHAINS=1` makes a missing toolchain a failure, so no skip is ever cached.
const PATCHKIT_LIB_TESTS = (crate) => ({
  env: { DIGI_REQUIRE_TOOLCHAINS: '1' },
  // only the crate with tests/*.rs and the binary has an integration target
  integration: crate === 'patchkit' || crate === 'patchkit-tools',
  inputs: [
    ...compileSourceOf(crate),
    // the contract of every module's Workbench queries reads each schema (tests/workbench_queries.rs)
    ...(crate === 'patchkit' ? ['{workspaceRoot}/modules/**/workbench/*.proto'] : []),
    '{workspaceRoot}/{modules,runtime,services}/**/module.toml',
    '{workspaceRoot}/{modules,runtime,services,ports/bindings}/**/build/**/*',
    '{workspaceRoot}/{modules,runtime,services,ports/bindings}/**/src/**/*',
    '{workspaceRoot}/{modules,runtime,services,ports/bindings}/**/include/**/*',
    '{workspaceRoot}/tests/fixtures/{modules,runtime,services}/**/*',
    '{workspaceRoot}/ports/*-*/**/*.toml',
    '{workspaceRoot}/ports/fw/**/*',
    '{workspaceRoot}/tools/patchkit/toolchain/**/*',
    '{workspaceRoot}/config/test-source-patterns.json',
    '{workspaceRoot}/runtime/core/vectors/workbench-vectors.json',
  ],
});
// patchkit-wasm has no Rust tests: apps/web/tests/*.wasm.test.ts run its binary.
export const LIB_TESTS = Object.fromEntries(
  Object.entries(patchkitCrates(PATCHKIT_LIB_TESTS)).filter(([c]) => c !== 'patchkit-wasm'),
);

// Normalized repo-relative roots of the path dependencies of a crate (all dependency tables).
export const pathDeps = (workspaceRoot, crateRoot, kinds = KINDS) => {
  const t = read(workspaceRoot, join(crateRoot, 'Cargo.toml'));
  const tables = [t, ...Object.values(t.target ?? {})].flatMap((s) => kinds.map((k) => s[k] ?? {}));
  const deps = tables.flatMap((tbl) =>
    Object.values(tbl)
      .filter((d) => d?.path)
      .map((d) => normalize(join(crateRoot, d.path))),
  );
  return [...new Set(deps)];
};

// Package names of the path dependencies of a crate, transitively (each is a project of this plugin).
const pathDepNames = (workspaceRoot, crateRoot, seen = new Set(), kinds = KINDS) => {
  for (const dep of pathDeps(workspaceRoot, crateRoot, kinds)) {
    const { name } = read(workspaceRoot, join(dep, 'Cargo.toml')).package;
    if (seen.has(name)) continue;
    seen.add(name);
    pathDepNames(workspaceRoot, dep, seen, kinds);
  }
  return [...seen].toSorted();
};

// `rust-tests` of a standalone crate: a crate with its own `[workspace]` and Cargo.lock inside a module directory (the
// service crates `services/*/dks`), so no member of the root workspace. modules.mjs gives it to every module
// project whose root holds such a crate. A crate with tests is cached (modules.mjs tags it `rust-cached`, so level `test` runs it):
// its tests read no firmware, out/ or dist/ data. A crate without tests gets no target: `cargo nextest --no-tests=pass` would still
// compile it and its dependencies in release (minutes cold, while it holds a benchlock slot) to run nothing, and `pack` builds it.
// The inputs are the project's own files
// (crate, Cargo.lock, tests), the production files of the projects it depends on by path (listed,
// transitively, from the Cargo.toml path dependencies) and the toolchain.
export const standaloneRustTests = (workspaceRoot, root) => {
  const manifest = join(root, 'Cargo.toml');
  if (!existsSync(join(workspaceRoot, manifest)) || !read(workspaceRoot, manifest).workspace) return null;
  if (!once(`hasRustTests\0${workspaceRoot}\0${root}`, () => hasRustTests(workspaceRoot, root))) return null;
  return {
    executor: 'nx:run-commands',
    cache: true,
    outputs: [],
    inputs: [
      // No `^production`: a module project's Nx dependencies (the module graph) are no inputs of its crate's tests; the
      // explicit list below is the crate's cargo closure.
      ...rustInputs(workspaceRoot, [], false),
      { input: 'production', projects: pathDepNames(workspaceRoot, root) },
      '{workspaceRoot}/tools/nx/rust-env.mjs',
      ...rustEnvInputs(read(workspaceRoot, 'mise.toml').tools.rust),
    ],
    options: {
      command: `node tools/nx/rust-env.mjs -- cargo nextest run --manifest-path ${manifest} --release --locked --offline`,
      cwd: '.',
    },
  };
};

const rustInputs = (workspaceRoot, dirs, upstream = true) => {
  const inputs = [
    'source',
    ...(upstream ? ['^production'] : []),
    ...(dirs.length ? [lockSlice(...dirs)] : []), // a standalone crate is its own workspace: its Cargo.lock is a project file
    RUST_ENV_NPM,
  ];
  if (existsSync(join(workspaceRoot, 'rust-toolchain.toml'))) inputs.push('{workspaceRoot}/rust-toolchain.toml');
  return inputs;
};

// HERMETIC crates whose clippy build stops on a deny-by-default lint, so nothing proves their reads: `rust-clippy` stays uncached until it is fixed.
// None today: a deny is fixed or allowed with its reason at the site, never left to stop the build (it hides the targets built on the crate).
export const CLIPPY_INCOMPLETE = {};
/** Whether `rust-clippy` of the crate is cached: a hermetic crate whose clippy build completes. */
export const clippyCached = (name) => name in HERMETIC && !(name in CLIPPY_INCOMPLETE);

// The extra files and variables of a cached crate and of its path dependencies: one set for the cache key and for cargo-depfiles.mjs.
export const declaredReads = (workspaceRoot, crateRoot, name) => {
  const own = (n) => HERMETIC[n] ?? LIB_TESTS[n]?.inputs ?? [];
  // a dependency's `!` exclusions apply to its own globs only
  const dependencies = pathDepNames(workspaceRoot, crateRoot)
    .flatMap(own)
    .filter((e) => typeof e !== 'string' || !e.startsWith('!'));
  return [...new Set([...own(name), ...dependencies])];
};

// The variables every cached cargo target declares.
export const ENV_INPUTS = [
  'RUSTFLAGS',
  'CARGO_ENCODED_RUSTFLAGS',
  'CARGO_BUILD_TARGET',
  'RUSTC_WRAPPER',
  'RUSTC_WORKSPACE_WRAPPER',
];

// What a cargo build or test reads besides the sources: the compiler, the release profile and the flag variables.
const rustEnvInputs = (rust) => [
  { runtime: `rustup run ${rust} rustc -vV` },
  { runtime: 'node tools/nx/cargo-profile-env.mjs' },
  '{workspaceRoot}/tools/nx/cargo-profile-env.mjs',
  ...ENV_INPUTS.map((env) => ({ env })),
];

export const createNodesV2 = graphNodes(MANIFESTS, (files, _opts, ctx) =>
  files.flatMap((f) => {
    if (f !== 'Cargo.toml') return [];
    const inputsOf = (name) => rustInputs(ctx.workspaceRoot, [rootOf.get(name)]);
    const rootOf = new Map(
      workspaceMembers(ctx.workspaceRoot).map((r) => [read(ctx.workspaceRoot, join(r, 'Cargo.toml')).package.name, r]),
    );
    const reads = (name) => declaredReads(ctx.workspaceRoot, rootOf.get(name), name);
    const rust = read(ctx.workspaceRoot, 'mise.toml').tools.rust;
    const hermeticInputs = (name) => [
      'source',
      '^production',
      lockSlice(rootOf.get(name)),
      NO_NPM,
      ...(existsSync(join(ctx.workspaceRoot, 'rust-toolchain.toml')) ? ['{workspaceRoot}/rust-toolchain.toml'] : []),
      ...rustEnvInputs(rust),
    ];
    const cachedTests = (name, command, extra = [], env) => ({
      executor: 'nx:run-commands',
      cache: true,
      ...(LIB_TEST_OBJECTS[name] && {
        dependsOn: [{ projects: LIB_TEST_OBJECTS[name], target: 'fetch-objects' }],
      }),
      inputs: [...hermeticInputs(name), { env: 'RUST_TEST_THREADS' }, ...extra],
      outputs: [],
      options: { command, cwd: '.', ...(env && { env }) },
    });
    const rustTests = (name) =>
      name in HERMETIC || name in LIB_TESTS
        ? cachedTests(
            name,
            `node tools/nx/junit-archive.mjs ${name}${name in HERMETIC ? '' : '-lib'} target -- rustup run ${rust} cargo nextest run ${cachedTestArgs(name)}${
              ARTIFACT_TESTS[name] ? ` -E 'not (${ARTIFACT_TESTS[name]})'` : ''
            } && node tools/nx/cargo-depfiles.mjs tests ${name}`,
            reads(name),
            name in HERMETIC ? undefined : LIB_TESTS[name].env,
          )
        : {
            executor: 'nx:run-commands',
            cache: false,
            inputs: [
              ...inputsOf(name),
              '{workspaceRoot}/tools/nx/rust-env.mjs',
              ...(COMPILE_SOURCE[name] ?? []),
              ...(FIXTURE_SOURCE[name] ?? []),
            ],
            options: {
              command: `node tools/nx/rust-env.mjs${LINKS_GEN.has(name) ? ' --gen' : ''} -- cargo nextest run -p ${name}${withFeatures(name)} --release --locked --offline`,
              cwd: '.',
            },
          };
    // The rest of a crate with cached library tests: tests/*.rs and the binary's tests (firmware, toolchains, out/ data), uncached.
    const rustTestsIntegration = (name) => ({
      executor: 'nx:run-commands',
      cache: false,
      inputs: [
        ...inputsOf(name),
        '{workspaceRoot}/tools/nx/rust-env.mjs',
        ...(COMPILE_SOURCE[name] ?? []),
        ...(FIXTURE_SOURCE[name] ?? []),
        // The integration tests scan the module library, the devices and the ports at run time: an edit there selects them
        // (the library tests list the same files).
        ...LIB_TESTS[name].inputs,
        '{workspaceRoot}/devices/**/*',
      ],
      options: {
        command: `node tools/nx/rust-env.mjs -- cargo nextest run -p ${name} --bins --test '*'${LIB_TESTS[name].features ? ` --features ${LIB_TESTS[name].features}` : ''} --release --locked --offline`,
        cwd: '.',
        env: LIB_TESTS[name].env,
      },
    });
    // The artifact tests of a hermetic crate (ARTIFACT_TESTS), uncached.
    const artifactPacks = (name) => ARTIFACT_PACKS[name]?.(ctx.workspaceRoot);
    const artifactTests = (name) => ({
      executor: 'nx:run-commands',
      cache: false,
      ...(artifactPacks(name) && { dependsOn: [{ projects: artifactPacks(name).projects, target: 'pack' }] }),
      inputs: [
        ...inputsOf(name),
        '{workspaceRoot}/tools/nx/rust-env.mjs',
        ...HERMETIC[name],
        ...(artifactPacks(name) ? [{ dependentTasksOutputFiles: artifactPacks(name).files, transitive: false }] : []),
      ],
      options: {
        command: `node tools/nx/rust-env.mjs -- cargo nextest run -p ${name} --release --locked --offline -E '${ARTIFACT_TESTS[name]}'`,
        cwd: '.',
      },
    });
    // `rust-clippy`: the clippy ratchet on one crate (tools/nx/clippy.mjs; counts against tools/nx/clippy-baseline.json), over every target of
    // the crate: library, binaries, tests, examples and benches. It is so also the compile proof of every crate a change reaches through the
    // Nx graph: an edit of `periph` selects it for `digi-coupled`, `digi-control` and `digiemu-desktop` too.
    // Cached for the HERMETIC crates: cargo-depfiles.mjs proves their reads. The others read firmware, the generated core or out/ data at
    // run time. The crates that link the generated core and the desktop carry the tag `rust-local`: CI has neither (gate.mjs).
    const rustClippy = (name) => ({
      executor: 'nx:run-commands',
      cache: clippyCached(name),
      parallelism: true,
      inputs: clippyCached(name)
        ? [
            ...hermeticInputs(name),
            ...reads(name),
            '{workspaceRoot}/tools/nx/clippy.mjs',
            '{workspaceRoot}/tools/nx/rust-env.mjs',
            // the lint levels and limits every crate opts in to: [workspace.lints] of the root manifest
            '{workspaceRoot}/Cargo.toml',
            { runtime: `node tools/nx/clippy.mjs --limit ${name}` },
          ]
        : [...inputsOf(name), '{workspaceRoot}/tools/nx/rust-env.mjs', ...rustEnvInputs(rust)],
      outputs: [],
      options: { command: `node tools/nx/clippy.mjs ${name}`, cwd: '.' },
    });
    // `check-wasm`: the crates still compile for wasm32 (a `cargo check`, no artifact). The groups are the ones tools/nx/wasm.mjs builds
    // for the browser (tools/nx/wasm-crates.mjs), each in ONE cargo call as there, so the crates they share resolve one feature set
    // and compile once. `dkcontrols` has a check of its own: a `const` assert of its focus.rs compares `FOCUS_WORDS` with the size of `Focus` on a 32-bit target,
    // which a 64-bit host build cannot see. The target dir is the one of that build
    // (rust-env.mjs without --gen), so a build and a check share the compiled dependencies. Nothing here links the generated core:
    // digi-wasm-core is checked without the features `sharc` and `fast-wasm` of its coupled build (they link the generated SHARC core,
    // which CI lacks), so the code behind them stays unchecked here.
    const checkWasm = (names, features = []) => {
      const crates = names.map(wasmPackage);
      const flags = crates.map((c) => `-p ${c}`).join(' ');
      return {
        executor: 'nx:run-commands',
        cache: true,
        parallelism: true,
        description: `cargo check of ${crates.join(', ')} for wasm32-unknown-unknown: a native-only use in a crate the browser builds fails here, not in the integration build.`,
        inputs: [
          ...crates.flatMap(inputsOf),
          '{workspaceRoot}/tools/nx/rust-env.mjs',
          '{workspaceRoot}/tools/nx/wasm-crates.mjs',
          ...crates.flatMap((c) => COMPILE_SOURCE[c] ?? []),
          lockSlice(...crates.map((c) => rootOf.get(c))),
          ...rustEnvInputs(rust),
          { externalDependencies: ['smol-toml'] },
        ],
        outputs: [],
        options: {
          command: `node tools/nx/rust-env.mjs -- cargo check ${flags} --lib${features.length ? ` --features ${features.join(',')}` : ''} --target wasm32-unknown-unknown --locked --offline`,
          cwd: '.',
        },
      };
    };
    // The project that owns each group's wasm build target (`patchkit` and `dkprof` have `wasm`; the core is its own crate).
    const WASM_CHECKS = {
      [WASM_PATCHKIT_GROUP[0]]: WASM_PATCHKIT_GROUP,
      [WASM_DKPROF_GROUP[0]]: WASM_DKPROF_GROUP,
      [WASM_CORE]: [WASM_CORE],
      dkcontrols: ['dkcontrols'],
    };
    const projects = {};
    for (const root of workspaceMembers(ctx.workspaceRoot)) {
      const { name } = read(ctx.workspaceRoot, join(root, 'Cargo.toml')).package;
      projects[root] = {
        name,
        root,
        ...buildSourcesInput,
        tags: [
          'rust',
          ...(LINKS_GEN.has(name) || EMBEDS_UI.has(name) ? ['rust-local'] : []),
          ...(name in HERMETIC || name in LIB_TESTS ? ['rust-cached'] : []),
        ],
        targets: {
          'rust-clippy': rustClippy(name),
          ...(!NO_TESTS.has(name) && { 'rust-tests': rustTests(name) }),
          ...(LIB_TESTS[name]?.integration && {
            'rust-tests-integration':
              name in CACHED_INTEGRATION
                ? cachedIntegration(name, {
                    rust,
                    cachedTests,
                    inputs: [...reads(name), ...(FIXTURE_SOURCE[name] ?? []), ...CC_ENV],
                    env: LIB_TESTS[name].env,
                  })
                : rustTestsIntegration(name),
          }),
          ...(name in ARTIFACT_TESTS && { 'rust-tests-integration': artifactTests(name) }),
          ...(CLI[name] && {
            cli: cliTarget({
              ...CLI[name],
              inputs: [
                ...builtInputs(ctx.workspaceRoot, root, CLI[name].inputs),
                // A cached CLI hashes the files outside its crates that the build embeds and the toolchain it runs with.
                ...(CLI[name].cache
                  ? [
                      ...(COMPILE_SOURCE[name] ?? []),
                      lockSlice(root),
                      '{workspaceRoot}/.cargo/**/*',
                      '{workspaceRoot}/rust-toolchain*',
                      ...rustEnvInputs(read(ctx.workspaceRoot, 'mise.toml').tools.rust),
                      { env: 'CARGO_BUILD_RUSTFLAGS' },
                      { env: 'CARGO_HOME' },
                    ]
                  : []),
              ],
            }),
          }),
          ...(name in WASM_CHECKS && { 'check-wasm': checkWasm(WASM_CHECKS[name]) }),
          ...CRATE_TARGETS[name],
          ...GATE[name],
        },
      };
    }
    return [
      [f, { projects }],
      [f, { projects: ownClippyProjects(ctx.workspaceRoot, files) }],
    ];
  }),
);

export const createDependencies = (_opts, ctx) => {
  const mods = Object.values(ctx.projects).filter((p) => p.tags?.includes('rust'));
  return mods.flatMap((p) => {
    const file = join(p.root, 'Cargo.toml');
    return pathDeps(ctx.workspaceRoot, p.root)
      .map((path) => mods.find((m) => m.root === path)?.name)
      .filter((target) => target && target !== p.name)
      .map((target) => ({ source: p.name, target, sourceFile: file, type: DependencyType.static }));
  });
};
