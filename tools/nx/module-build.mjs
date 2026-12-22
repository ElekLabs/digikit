// Build and pack: the patchkit command, the build input lists and the build-objects, pack and pack-aliases targets.
// It does not hold device-test cache keys (device-test-keys.mjs) or the shape of test targets (device-tests.mjs).
import { dirname } from 'node:path';
import { profileFilesOf } from './device-files.mjs';
import {
  packOut,
  packMap,
  packMapNames,
  servicesOut,
  manifestClosure,
  manifestArgs,
  packDevices,
} from './module-manifests.mjs';
import { BUILD_SOURCES, NOT_DOCS_OR_CONFIG } from './not-build-inputs.mjs';
import { packSourceInputs } from './pack-inputs.mjs';
import { RUST_PIN } from './toolchain-pins.mjs';

// Commands run with cwd '.' (the workspace root); Nx accepts {workspaceRoot} only at the start of an option.
export const PK = 'dist/patchkit/patchkit --root .';
// Shared compiler/contract surfaces. Optional implementation sources are named by their consumers.
export const SHARED_SDK_INPUTS = [
  '{workspaceRoot}/sdk/decl/**/*.toml',
  '{workspaceRoot}/sdk/proto/**/*.proto',
  '{workspaceRoot}/sdk/include/**/*',
  '{workspaceRoot}/sdk/dsp/contract/**/*',
  '{workspaceRoot}/sdk/dsp/**/*',
  '{workspaceRoot}/runtime/core/vectors/**/*',
  // The SDK guides and the generated register table (sdk/dsp/README.md, REGISTERS.md) are documents; no build or test reads them.
  ...NOT_DOCS_OR_CONFIG,
];
export const ALL_MANIFESTS = new Set([
  '{workspaceRoot}/{modules,runtime,services}/**/module.toml',
  '{workspaceRoot}/tests/fixtures/modules/**/module.toml',
]);
// Build/pack producers do not read acceptance tests. Nx's implicit ^default input would
// otherwise turn a harness-only edit into a changed image output for every consumer.
// Plugin sources are not inputs: Nx hashes each project's resolved configuration, so a plugin edit reaches only targets whose definition changes.
// A pack or object build reads the SDK headers its sources include, not every header: packSourceInputs lists those.
const SDK_INCLUDE_GLOB = '{workspaceRoot}/sdk/include/**/*';
const DEVICE_PROFILES = '{workspaceRoot}/devices/*.toml';
export const BUILD_INPUTS = [
  BUILD_SOURCES,
  `^${BUILD_SOURCES}`,
  'jsToolchain',
  { dependentTasksOutputFiles: '**/*', transitive: true },
  // gen reads the library manifests and device facts; builders read shared SDK headers and pins.
  ...ALL_MANIFESTS,
  // pack and build-objects run the Rust patchkit binary (its build output arrives through dependentTasksOutputFiles, so the workspace
  // Cargo.toml and Cargo.lock are no inputs: a Rust object is staged from its own crate and path dependencies, packSourceInputs), which reads devices/*.toml and the toolchain pins;
  // pk_toolchains.py pins the m68k compiler; there is no Python on this path.
  DEVICE_PROFILES,
  ...SHARED_SDK_INPUTS,
  '{workspaceRoot}/tools/patchkit/toolchain/**/*',
  '{workspaceRoot}/tools/patchkit/pk_toolchains.py',
  '{workspaceRoot}/.cargo/**/*',
  '{workspaceRoot}/rust-toolchain*',
  '{workspaceRoot}/tools/nx/toolchain-pins.mjs',
  RUST_PIN,
];

// These commands receive an explicit library; shared devices, SDK and tool inputs stay conservative.
export const scopedManifestInputs = (inputs, manifests) => [
  ...inputs.filter((input) => !ALL_MANIFESTS.has(input)),
  ...manifests.map((file) => `{workspaceRoot}/${file}`),
];

// Core generation reads the allocation providers and declarations of the complete core library.
// Build inputs follow manifest/source ownership, never the module's acceptance relationships.
// `devices` (the shorts a pack is built for) narrows the device profiles to theirs: a pack reads no other device's data.
export const packInputs = (workspaceRoot, byId, manifests, own, devices) => [
  // patchkit pack loads the port declarations (Registry::from_dir) and checks the hook sites against them; PATCHKIT_MODULES adds module roots
  // (an override refuses reuse: firmware-hash.mjs --overrides, as the device-images target).
  '{workspaceRoot}/ports/*-*/**/*.toml',
  '{workspaceRoot}/ports/fw/**/*',
  '{workspaceRoot}/tools/nx/firmware-hash.mjs',
  '{workspaceRoot}/tools/nx/device-inputs.mjs',
  { runtime: 'node tools/nx/firmware-hash.mjs --overrides' },
  ...scopedManifestInputs(
    BUILD_INPUTS.filter((input) => input !== `^${BUILD_SOURCES}` && input !== SDK_INCLUDE_GLOB).flatMap((input) =>
      input === DEVICE_PROFILES ? profileFilesOf(devices, workspaceRoot).map((g) => `{workspaceRoot}/${g}`) : [input],
    ),
    manifests,
  ),
  ...packSourceInputs(workspaceRoot, byId, manifests, { own }),
];

// Like pack, build-objects reads the sources of the module's manifest closure (packSourceInputs) and the patchkit binary it
// runs, not the production files of every graph dependency (`^production` reached the test harness and its packages).
// Cached: its outputs are the tracked .dko.json files, so a hit restores the bytes a build of these inputs wrote; a stale committed
// object is rewritten (and left modified in the tree for the developer to commit), an unchanged one costs nothing.
export const buildObjectsTarget = (workspaceRoot, byId, m, root, objects, coreBuilds, coreManifests) => ({
  executor: 'nx:run-commands',
  cache: true,
  inputs: [
    ...scopedManifestInputs(
      BUILD_INPUTS.filter((input) => input !== `^${BUILD_SOURCES}` && input !== SDK_INCLUDE_GLOB),
      coreManifests,
    ),
    ...packSourceInputs(workspaceRoot, byId, manifestClosure(byId, [m.id])),
    // A changed generator changes the objects: the patchkit sources are inputs besides the binary it runs.
    { input: BUILD_SOURCES, projects: ['patchkit'] },
  ],
  description: 'Check generated sources, then incrementally build committed core objects; may update tracked outputs.',
  dependsOn: [
    'sdk:check-generated',
    'patchkit:cli',
    ...(m.requires ?? []).filter((id) => coreBuilds.has(id)).map((id) => `${id}:build-objects`),
  ],
  // `patchkit build` also rewrites the system package object ([system_package]) and the object the package links in
  // ([package_part], the DIGIKIT menu): a task that reads one names it through this target.
  outputs: [
    ...objects,
    ...[
      byId.get(m.id)?.doc.system_package,
      byId.get(m.id)?.doc.package_part,
      byId.get(m.id)?.doc.package_shared,
    ].filter(Boolean),
  ]
    .filter((o) => o.sources?.length)
    .flatMap((o) => [
      o.path,
      o.path.replace(/\.dko\.json$/, '.dko.prov.json'),
      // the origin note: from which sources the file was built; it goes with the object when Nx restores it
      o.path.replace(/\.dko\.json$/, '.dko.origin.json'),
      // the compiler's names of a Rust object (a canonical object, patchkit-build `canon`)
      ...(o.sources.some((f) => f.endsWith('Cargo.toml')) ? [o.path.replace(/\.dko\.json$/, '.dko.names.json')] : []),
    ])
    .map((path) => `{workspaceRoot}/${root}/${path}`),
  options: {
    commands: [
      `${PK} gen --modules ${m.id} ${manifestArgs(coreManifests)} --check --scope modules`,
      `${PK} build ${root}`,
    ],
    parallel: false,
    cwd: '.',
  },
});

// A test that reads a core module's object gets it from the objects store, never from a build (CI has no m68k toolchain):
// `patchkit objects fetch` makes each object file equal to the store's build of its committed sidecar.
export const fetchObjectsTarget = (root, objects) => {
  const files = objects.filter((o) => o.sources?.length).map((o) => `${root}/${o.path}`);
  return {
    executor: 'nx:run-commands',
    cache: false,
    description: 'Materialise the module core objects from the objects store (patchkit objects fetch); never builds.',
    dependsOn: ['patchkit:cli'],
    outputs: files
      .flatMap((f) => [f, f.replace(/\.dko\.json$/, '.dko.origin.json')])
      .map((f) => `{workspaceRoot}/${f}`),
    options: { command: `${PK} objects fetch ${files.join(' ')}`, cwd: '.' },
  };
};

// `patchkit services` maps the NEEDS of a packed file to the service modules of all manifests: their manifests are inputs of the pack target besides its closure.
const serviceManifests = (byId) =>
  [...byId.values()].filter(({ manifest }) => manifest.role === 'service').map(({ file }) => file);

// A core module's pack reads its committed objects as files (`load_object` rebuilds stale objects only for content modules), so
// it runs after the module's own `build-objects` (which in turn runs those of the core modules it requires). Any pack reads the committed objects of the core modules it requires
// (the symbols its imports resolve to), so it runs after their `build-objects` too: a new object (`relay.dko.json` of core/runtime) exists before the pack reads it.
export const packTarget = (workspaceRoot, byId, m, devices, hasObjects = false, coreBuilds = new Set()) => {
  // A pack links the exports of the service objects it imports: they are written by the services' `build-objects`, which must have finished.
  const serviceBuilds = [...byId]
    .filter(([id, { manifest }]) => manifest.role === 'service' && coreBuilds.has(id) && id !== m.id)
    .map(([id]) => `${id}:build-objects`);
  const manifests = manifestClosure(byId, [m.id]);
  return {
    executor: 'nx:run-commands',
    cache: true, // inputs: the manifest closure's sources, the SDK, the device files, the toolchain and the patchkit binary (by content)
    inputs: [
      ...packInputs(workspaceRoot, byId, manifests, m.id, devices),
      ...serviceManifests(byId).map((file) => `{workspaceRoot}/${file}`),
    ],
    dependsOn: [
      'patchkit:cli',
      ...(hasObjects ? ['build-objects'] : []),
      ...new Set([
        ...serviceBuilds,
        ...(m.requires ?? []).filter((id) => coreBuilds.has(id)).map((id) => `${id}:build-objects`),
      ]),
    ],
    outputs: devices.flatMap((d) => [
      `{workspaceRoot}/${packOut(d, m)}`,
      `{workspaceRoot}/${packMap(d, m)}`,
      `{workspaceRoot}/${packMapNames(d, m)}`,
      `{workspaceRoot}/${servicesOut(d, m)}`,
    ]),
    options: {
      commands: [
        `mkdir -p ${devices.map((d) => dirname(packOut(d, m))).join(' ')}`,
        ...devices.map(
          (d) =>
            `${PK} pack ${m.id} ${manifestArgs(manifests)} --device ${d} --addrmap ${packMap(d, m)} -o ${packOut(d, m)} && ${PK} services --device ${d} ${packOut(d, m)} > ${servicesOut(d, m)}`,
        ),
      ],
      parallel: false,
      cwd: '.',
    },
  };
};

// A module with a `workbench.toml` keeps a generated `workbench/gen/settings.ts` and `workbench_descriptor.h`; one with `generators/*/generator.toml` keeps
// `generators.ts` and the generated C of its generators there; one with a `workbench/*.proto` keeps the protobuf-es files and the methods list. The check fails
// when one is missing or differs from what `patchkit workbench-ts` writes. It reads the declaration files (the generators' too), everything in `workbench/` (the proto and the generated files), the SDK options schema, the generator of
// packages/wire with its package.json (the protobuf-es version), the JS toolchain and the patchkit binary (the output of `patchkit:cli`).
export const workbenchTsCheckTarget = (root) => ({
  executor: 'nx:run-commands',
  cache: true,
  inputs: [
    `{workspaceRoot}/${root}/workbench.toml`,
    `{workspaceRoot}/${root}/module.toml`,
    `{workspaceRoot}/${root}/generators/**/generator.toml`,
    `{workspaceRoot}/${root}/generators/**/generate.c`,
    `{workspaceRoot}/${root}/workbench/**/*`,
    '{workspaceRoot}/sdk/proto/**/*',
    '{workspaceRoot}/packages/wire/scripts/*.ts',
    '{workspaceRoot}/packages/wire/package.json',
    'jsToolchain',
    { dependentTasksOutputFiles: '**/*', transitive: true },
  ],
  dependsOn: ['patchkit:cli'],
  outputs: [],
  options: { command: `${PK} workbench-ts ${root} --check`, cwd: '.' },
});

// The page bundle of a module with `workbench/index.tsx`: one deterministic ES module (packages/module-ui/scripts/build-page.mjs) in dist/module-pages/<id>/,
// which `patchkit dkmod export` packs and the site publishes. Inputs: the module's own sources and manifest, the script, and the packages Vite and the Solid
// compiler read; `solid-js`, `@digi/module-ui` and the protobuf runtime stay external, so their sources are no input.
export const pageBundleTarget = (root, id) => ({
  executor: 'nx:run-commands',
  cache: true,
  inputs: [
    `{workspaceRoot}/${root}/module.toml`,
    `{workspaceRoot}/${root}/workbench/**/*`,
    '{workspaceRoot}/packages/module-ui/scripts/build-page.mjs',
    'jsToolchain',
    { externalDependencies: ['vite', 'vite-plugin-solid'] },
  ],
  outputs: [`{workspaceRoot}/dist/module-pages/${id}`],
  options: {
    command: `node packages/module-ui/scripts/build-page.mjs ${root} dist/module-pages/${id}`,
    cwd: '.',
  },
});

// `.dkmod` export of a module: the patchkit binary packs the module folder (and the page bundle of a module with `workbench/index.tsx`, built first).
// `mise run module:export -- ID [-o FILE]` runs it (`-o` becomes `--args=--out=FILE`). By default the target writes and declares dist/dkmod/ID-VERSION.dkmod:
// a declared output under out/ is wrong, because out/ is a symlink in a worktree and a cache replay replaces the link with a real directory.
export const dkmodExportTarget = (id, hasPage, version) => ({
  executor: 'nx:run-commands',
  // not cached: an export takes seconds, and a run with another --out must write that file, not replay
  cache: false,
  dependsOn: ['patchkit:cli', ...(hasPage ? ['page-bundle'] : [])],
  inputs: ['default', { dependentTasksOutputFiles: '**/*' }, { externalDependencies: [] }],
  outputs: [`{workspaceRoot}/dist/dkmod/${id.replace(/\//g, '-')}-${version}.dkmod`],
  options: {
    command: `${PK} dkmod export ${id} -o {args.out}`,
    args: `--out=dist/dkmod/${id.replace(/\//g, '-')}-${version}.dkmod`,
    cwd: '.',
  },
});

// Returns undefined when no record names an alias with a known source module.
export const packAliasesTarget = (workspaceRoot, byId, recs) => {
  const aliasCmds = [];
  const aliasDirs = new Set();
  const aliasDeviceSet = new Set();
  const aliasOutputs = [];
  const aliasSources = new Set();
  const sourceOfAlias = new Map();
  const aliasOfOutput = new Map();
  for (const rec of recs)
    for (const [alias, source] of Object.entries(rec.aliases ?? {})) {
      // A source outside the scanned module.toml files has no manifest: its devices are unknown, skip it.
      const src = byId.get(source);
      if (!src) continue;
      const previous = sourceOfAlias.get(alias);
      if (previous && previous !== source) throw new Error(`Pack alias ${alias} names both ${previous} and ${source}`);
      sourceOfAlias.set(alias, source);
      aliasSources.add(source);
      for (const d of packDevices(src.manifest)) {
        aliasDeviceSet.add(d);
        const output = packOut(d, src.manifest, alias);
        const existing = aliasOfOutput.get(output);
        if (existing && existing !== alias)
          throw new Error(`Pack aliases ${existing} and ${alias} both write ${output}`);
        aliasOfOutput.set(output, alias);
        aliasDirs.add(dirname(output));
        aliasCmds.push(
          `${PK} pack ${source} ${manifestArgs(manifestClosure(byId, [source]))} --device ${d} --name ${alias} -o ${output} && ${PK} services --device ${d} ${output} > ${servicesOut(d, src.manifest, alias)}`,
        );
        aliasOutputs.push(`{workspaceRoot}/${output}`, `{workspaceRoot}/${servicesOut(d, src.manifest, alias)}`);
      }
    }
  if (!aliasCmds.length) return undefined;
  return {
    executor: 'nx:run-commands',
    cache: true,
    inputs: packInputs(workspaceRoot, byId, manifestClosure(byId, [...aliasSources]), undefined, [...aliasDeviceSet]),
    dependsOn: ['patchkit:cli', ...[...aliasSources].map((s) => `${s}:pack`)],
    outputs: aliasOutputs,
    options: {
      commands: [`mkdir -p ${[...aliasDirs].join(' ')}`, ...aliasCmds],
      parallel: false,
      cwd: '.',
    },
  };
};
