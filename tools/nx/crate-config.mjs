// What each workspace crate says about itself: Cargo.toml (name, path dependencies) and its own project.json (cache, features, files
// read outside its folder). The one reader for the Nx plugin (tools/nx/plugins/cargo-crates.mjs) and the tools that ask about a crate.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pathDepNames, workspaceMembers } from './cargo-members.mjs';
import { CC_ENV } from './rust-inputs.mjs';
import { hasRustTests } from './test-source.mjs';
import { read } from './toml.mjs';

const REPO = fileURLToPath(new URL('../..', import.meta.url));

const crateAt = (workspaceRoot, dir) => {
  const file = join(workspaceRoot, dir, 'project.json');
  const config = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {};
  const tests = config.targets?.['rust-tests'] ?? {};
  return {
    name: read(workspaceRoot, join(dir, 'Cargo.toml')).package.name,
    dir,
    config,
    /** Whether the plugin gives it `rust-tests`: it has tests, does not refuse the target and has no command of its own. */
    hasTests: () =>
      !config.tags?.includes('no-rust-tests') && !tests.options?.command && hasRustTests(workspaceRoot, dir),
    cached: tests.cache !== false,
    clippyCached: config.targets?.['rust-clippy']?.cache !== false,
    // only the library tests are cached; `tests/*.rs` and the binaries' tests are `rust-tests-integration`
    lib: Boolean(tests.metadata?.lib),
    gen: Boolean(tests.metadata?.gen), // links the generated SHARC core: tools/nx/rust-env.mjs --gen
    features: tests.metadata?.features,
    env: tests.options?.env,
  };
};

export const crates = (workspaceRoot = REPO) =>
  workspaceMembers(workspaceRoot).map((dir) => crateAt(workspaceRoot, dir));
const byName = (workspaceRoot, name) => crates(workspaceRoot).find((c) => c.name === name);

/** The nextest filter of the tests that read a built artifact: `tests/artifact_*.rs`, plus an inline case the crate names. */
export const artifactFilter = (workspaceRoot, { dir, config }) => {
  const folder = join(workspaceRoot, dir, 'tests');
  const binaries = existsSync(folder)
    ? readdirSync(folder)
        .filter((f) => /^artifact_.*\.rs$/.test(f))
        .toSorted()
    : [];
  const own = config.targets?.['rust-tests']?.metadata?.artifactFilter;
  return [...(own ? [own] : []), ...binaries.map((f) => `binary(${f.slice(0, -3)})`)].join(' | ') || undefined;
};

/** The cached `rust-tests` by crate: of the whole crate (its reads), of the library only, and the artifact filters. */
export const crateTables = (workspaceRoot = REPO) => {
  const tables = { HERMETIC: {}, LIB_TESTS: {}, ARTIFACT_TESTS: {} };
  for (const c of crates(workspaceRoot)) {
    if (!c.cached || !c.hasTests()) continue;
    if (c.lib) tables.LIB_TESTS[c.name] = { features: c.features };
    else tables.HERMETIC[c.name] = c.config.namedInputs?.reads ?? [];
    const filter = artifactFilter(workspaceRoot, c);
    if (filter && !c.lib) tables.ARTIFACT_TESTS[c.name] = filter;
  }
  return tables;
};

export const LINKS_GEN = new Set(
  crates()
    .filter((c) => c.gen)
    .map((c) => c.name),
);
/** Whether `rust-clippy` of the crate is cached. */
export const clippyCached = (name) => byName(REPO, name)?.clippyCached ?? false;

/** The cargo arguments of a crate's cached tests: what `rust-tests` runs and what cargo-depfiles.mjs asks cargo about again. */
export const testArgs = ({ name, lib, features }) =>
  `-p ${name}${lib ? ' --lib' : ''}${features ? ` --features ${features}` : ''} --release --locked --offline --target-dir dist/cargo-tests`;
export const cachedTestArgs = (name) => testArgs(byName(REPO, name));

// The crate's `reads` as a list of inputs, with the named inputs it refers to expanded (`ccEnv` is the plugin's).
const expand = (list, named) =>
  list.flatMap((e) => (e === 'ccEnv' ? CC_ENV : typeof e === 'string' && named[e] ? expand(named[e], named) : [e]));

/** The extra files and variables of a crate and of its path dependencies: what `reads` and `^reads` resolve to. */
export const declaredReads = (workspaceRoot, crateRoot) => {
  const all = crates(workspaceRoot);
  const names = pathDepNames(workspaceRoot, crateRoot);
  const own = (c) => expand(c.config.namedInputs?.reads ?? [], c.config.namedInputs ?? {});
  // a dependency's `!` exclusions apply to its own globs only
  const dependencies = all
    .filter((c) => names.includes(c.name))
    .flatMap(own)
    .filter((e) => typeof e !== 'string' || !e.startsWith('!'));
  return [...new Set([...own(all.find((c) => c.dir === crateRoot)), ...dependencies])];
};
