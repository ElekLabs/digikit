// What a cargo command reads besides the crate's sources: the general input lists of the Rust targets (tools/nx/plugins/cargo-crates.mjs
// and tools/nx/modules.mjs), and `rust-tests` of a standalone crate.
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { pathDepNames } from './cargo-members.mjs';
import { once } from './graph-build.mjs';
import { hasRustTests } from './test-source.mjs';
import { read } from './toml.mjs';

// A target that runs tools/nx/rust-env.mjs also hashes smol-toml, which that script imports.
const RUST_ENV_NPM = { externalDependencies: ['smol-toml'] };

// The slice of Cargo.lock and of the root manifest that the packages see (tools/nx/cargo-lock-slice.mjs): a lock or manifest change that reaches no crate of
// their closure selects nothing. Replaces the whole Cargo.toml and Cargo.lock as inputs.
export const lockSlice = (...dirs) => ({ runtime: `node tools/nx/cargo-lock-slice.mjs --dir ${dirs.join(' ')}` });

// The variables every cached cargo target declares.
export const ENV_INPUTS = [
  'RUSTFLAGS',
  'CARGO_ENCODED_RUSTFLAGS',
  'CARGO_BUILD_TARGET',
  'RUSTC_WRAPPER',
  'RUSTC_WORKSPACE_WRAPPER',
];

/** What a cargo build or test reads besides the sources: the compiler, the release profile and the flag variables. */
export const rustEnvInputs = (rust) => [
  { runtime: `rustup run ${rust} rustc -vV` },
  { runtime: 'node tools/nx/cargo-profile-env.mjs' },
  '{workspaceRoot}/tools/nx/cargo-profile-env.mjs',
  ...ENV_INPUTS.map((env) => ({ env })),
];

// The variables a build.rs with the `cc` crate watches, for the hosts we build on (the named input `ccEnv`).
const CC_HOSTS = [
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'x86_64-unknown-linux-gnu',
  'aarch64-unknown-linux-gnu',
];
export const CC_ENV = [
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

export const rustInputs = (workspaceRoot, dirs, upstream = true) => {
  const inputs = [
    'source',
    ...(upstream ? ['^production'] : []),
    ...(dirs.length ? [lockSlice(...dirs)] : []), // a standalone crate is its own workspace: its Cargo.lock is a project file
    RUST_ENV_NPM,
  ];
  if (existsSync(join(workspaceRoot, 'rust-toolchain.toml'))) inputs.push('{workspaceRoot}/rust-toolchain.toml');
  return inputs;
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
