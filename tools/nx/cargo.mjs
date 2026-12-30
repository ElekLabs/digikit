// Nx plugin: one project per Cargo workspace member (read from Cargo.toml files, cargo is not run), with the same targets for every
// crate. Edges: path dependencies between members, in every dependency table. What differs between crates is in their project.json
// (docs/TESTING.md "Rust crates"). `rust-tests` is cached (cargo nextest into dist/cargo-tests) unless the crate says `"cache": false`,
// which runs it through tools/nx/rust-env.mjs.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DependencyType } from '@nx/devkit';
import { CACHED_INTEGRATION, cachedIntegration } from './cached-integration.mjs';
import { pathDepNames, pathDeps } from './cargo-members.mjs';
import { crates, testArgs } from './crate-config.mjs';
import { deviceImageTargets } from './device-image-targets.mjs';
import { graphNodes } from './graph-build.mjs';
import { modulesDeclaring } from './module-manifests.mjs';
import { buildSourcesInput, NOT_BUILD_INPUTS } from './not-build-inputs.mjs';
import { MANIFESTS, ownClippyProjects } from './own-clippy.mjs';
import { CC_ENV, lockSlice, rustEnvInputs, rustInputs } from './rust-inputs.mjs';
import { read } from './toml.mjs';
import { WASM_CORE, WASM_DKPROF_GROUP, WASM_PATCHKIT_GROUP, wasmPackage } from './wasm-crates.mjs';

// Cargo runs no npm package: without an `externalDependencies` entry Nx hashes every external dependency.
const NO_NPM = { externalDependencies: [] };
const BUILT_KINDS = ['dependencies', 'build-dependencies'];
const RUST_ENV = '{workspaceRoot}/tools/nx/rust-env.mjs';
const READS = ['reads', '^reads'];
const readdirNames = (dir) => (existsSync(dir) ? readdirSync(dir) : []);
const run = (command, rest) => ({ executor: 'nx:run-commands', ...rest, options: { command, cwd: '.' } });

const targetsOf = (root, rust, crate) => {
  const { name, dir, packs } = crate;
  const plain = rustInputs(root, [dir]);
  const hermetic = ['source', '^production', lockSlice(dir), NO_NPM, ...plain.slice(4), ...rustEnvInputs(rust)];
  const cargo = `node tools/nx/rust-env.mjs${crate.gen ? ' --gen' : ''} -- cargo nextest run -p ${name}`;
  const cachedTests = (_name, command, extra, env) => ({
    ...run(command, { cache: true, inputs: [...hermetic, { env: 'RUST_TEST_THREADS' }, ...extra], outputs: [] }),
    ...(env && { options: { command, cwd: '.', env } }),
  });
  if (crate.gen && (crate.cached || crate.clippyCached))
    throw new Error(
      `${dir}/project.json: a crate with metadata.gen needs "cache": false on rust-tests and rust-clippy`,
    );
  const targets = {};
  // the clippy ratchet on one crate (tools/nx/clippy.mjs), over every target of it: also the compile proof of every crate a change
  // reaches. A cached one has its reads proved by cargo-depfiles.mjs.
  targets['rust-clippy'] = run(`node tools/nx/clippy.mjs ${name}`, {
    cache: crate.clippyCached,
    parallelism: true,
    inputs: crate.clippyCached
      ? [
          ...hermetic,
          ...READS,
          '{workspaceRoot}/tools/nx/clippy.mjs',
          RUST_ENV,
          '{workspaceRoot}/Cargo.toml', // [workspace.lints]
          { runtime: `node tools/nx/clippy.mjs --limit ${name}` },
        ]
      : [...plain, RUST_ENV, ...rustEnvInputs(rust)],
    outputs: [],
  });
  if (!crate.hasTests()) return targets;
  const build = `${cargo}${crate.features ? ` --features ${crate.features}` : ''} --release --locked --offline`;
  const artifacts = crate.artifacts();
  const archived = `node tools/nx/junit-archive.mjs ${name}${crate.lib ? '-lib' : ''} target -- rustup run ${rust} cargo nextest run`;
  targets['rust-tests'] = crate.cached
    ? cachedTests(
        name,
        `${archived} ${testArgs(crate)}${artifacts ? ` -E 'not (${artifacts})'` : ''} && node tools/nx/cargo-depfiles.mjs tests ${name}`,
        READS,
      )
    : run(`${build}${artifacts && !crate.lib ? ` -E 'not (${artifacts})'` : ''}`, {
        cache: false,
        inputs: [...plain, RUST_ENV, ...READS],
      });
  const uncached = (command, more) => run(command, { cache: false, inputs: [...plain, RUST_ENV, ...READS, ...more] });
  const testFiles = readdirNames(join(root, dir, 'tests')).filter((f) => f.endsWith('.rs'));
  if (crate.lib && testFiles.length) {
    // the integration tests scan the module library, the devices and the ports at run time
    const integration = (tests, label) => {
      if (name in CACHED_INTEGRATION)
        return cachedIntegration(name, { rust, cachedTests, inputs: READS, env: crate.env, tests, label });
      const target = uncached(`${cargo} ${tests} --release --locked --offline`, ['{workspaceRoot}/devices/**/*']);
      target.options.env = crate.env;
      return target;
    };
    targets['rust-tests-integration'] = integration("--bins --test '*'", 'integration');
    // the tests that need the stock firmware, which CI does not have (docs/TESTING.md "What test:all leaves to CI")
    if (testFiles.some((f) => f.startsWith('stock_')))
      targets['rust-tests-stock'] = integration("--test 'stock_*'", 'stock');
  } else if (artifacts && !crate.lib) {
    const projects = packs && [...new Set([...(packs.also ?? []), ...modulesDeclaring(root, packs.kind)])];
    targets['rust-tests-integration'] = {
      ...uncached(
        `${build} -E '${artifacts}'`,
        packs ? [{ dependentTasksOutputFiles: 'dist/modules/*/*.dkm', transitive: false }] : [],
      ),
      ...(packs && { dependsOn: [{ projects, target: 'pack' }] }),
    };
  }
  return targets;
};

// `check-wasm`: the crates still compile for wasm32 (a `cargo check`, no artifact), one cargo call per group of tools/nx/wasm.mjs
// (tools/nx/wasm-crates.mjs), on the group's first project. `dkcontrols` has a check of its own: a `const` assert of its focus.rs
// compares `FOCUS_WORDS` with a size that only a 32-bit target shows.
const WASM_CHECKS = [WASM_PATCHKIT_GROUP, WASM_DKPROF_GROUP, [WASM_CORE], ['dkcontrols']];
const checkWasm = (names, dirOf) => {
  const members = names.map(wasmPackage);
  const flags = members.map((c) => `-p ${c}`).join(' ');
  return run(
    `node tools/nx/rust-env.mjs -- cargo check ${flags} --lib --target wasm32-unknown-unknown --locked --offline`,
    {
      cache: true,
      parallelism: true,
      description: `cargo check of ${members.join(', ')} for wasm32-unknown-unknown: a native-only use in a crate the browser builds fails here, not in the integration build.`,
      inputs: [
        'source',
        '^production',
        { externalDependencies: ['smol-toml'] },
        ...members.map((c) => lockSlice(dirOf.get(c))),
        lockSlice(...members.map((c) => dirOf.get(c))),
        RUST_ENV,
        '{workspaceRoot}/tools/nx/wasm-crates.mjs',
        ...(names === WASM_PATCHKIT_GROUP ? ['^compileSource'] : []), // what patchkit-wasm embeds
        'rustEnv',
      ],
      outputs: [],
    },
  );
};

// What a crate's project.json asks a script to compute for one of its own targets.
const computed = (root, { dir, config }) => {
  const targets = {};
  // the build of a CLI compiles the normal and build dependencies of its crate, never their dev-dependencies
  if (config.targets?.cli) {
    const projects = pathDepNames(root, dir, BUILT_KINDS);
    targets.cli = { inputs: [{ input: 'buildSources', projects }, { input: 'compileSource', projects }, NO_NPM] };
  }
  for (const [target, { metadata }] of Object.entries(config.targets ?? {}))
    if (metadata?.packsFrom) {
      const { modules } = JSON.parse(readFileSync(join(root, metadata.packsFrom), 'utf8'));
      targets[target] = { dependsOn: modules.map((id) => `${id}:pack`) };
    }
  return { ...targets, ...(config.metadata?.deviceImages && deviceImageTargets()) };
};

export const createNodesV2 = graphNodes(MANIFESTS, (files, _opts, { workspaceRoot: root }) =>
  files.flatMap((f) => {
    if (f !== 'Cargo.toml') return [];
    const rust = read(root, 'mise.toml').tools.rust;
    const namedInputs = {
      ...buildSourcesInput.namedInputs,
      // a crate's project.json replaces these two
      reads: [],
      compileSource: [],
      notCompiled: NOT_BUILD_INPUTS,
      rustEnv: rustEnvInputs(rust),
      ccEnv: CC_ENV,
    };
    const projects = {};
    const members = crates(root);
    const dirOf = new Map(members.map((c) => [c.name, c.dir]));
    for (const crate of members) {
      const tags = ['rust', ...(crate.gen ? ['rust-local'] : [])];
      if (crate.cached && crate.hasTests()) tags.push('rust-cached');
      const targets = { ...targetsOf(root, rust, crate), ...computed(root, crate) };
      const group = WASM_CHECKS.find((names) => names[0] === crate.name);
      if (group) targets['check-wasm'] = checkWasm(group, dirOf);
      projects[crate.dir] = { name: crate.name, root: crate.dir, namedInputs, tags, targets };
    }
    return [
      [f, { projects }],
      [f, { projects: ownClippyProjects(root, files) }],
    ];
  }),
);

export const createDependencies = (_opts, ctx) => {
  const mods = Object.values(ctx.projects).filter((p) => p.tags?.includes('rust'));
  return mods.flatMap((p) =>
    pathDeps(ctx.workspaceRoot, p.root)
      .map((path) => mods.find((m) => m.root === path)?.name)
      .filter((target) => target && target !== p.name)
      .map((target) => ({
        source: p.name,
        target,
        sourceFile: join(p.root, 'Cargo.toml'),
        type: DependencyType.static,
      })),
  );
};
