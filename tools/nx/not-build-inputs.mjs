// The files that no build reads: unit-test sources, Markdown, Nx project files and service surface baselines (surface.toml). One list of negated globs, appended to the inputs
// of the targets that build (CLIs, the daemons, the core objects and packs) and of the suites downstream of them, so an edit of such a
// file re-keys no build and selects no device or emulator suite. Proof of what a build reads: the cargo dep-info check
// (`node tools/nx/cargo-depfiles.mjs`), packages/patchkit-firmware/build.rs (its source hash skips `tests`), and the patchkit build,
// which takes its sources from `module.toml` and `#include` (tools/nx/pack-inputs.mjs).
// tools/nx/emud-key.mjs (`isNotBuildInput`) leaves out the same files from the daemon content key.
import { testSourceGlobs } from './test-source.mjs';

// Where a test directory is a unit-test source. The top-level `tests/` holds fixtures that builds do read (path dependencies of
// `runtime/core/src/rs`, `include_str!` of `tests/scenarios`), so it is no root here.
export const TEST_ROOTS = '{workspaceRoot}/{packages,modules,runtime,services,ports/bindings}';

/** Basename patterns of the files no build reads: Markdown and service surface baselines. `*.x` is a suffix, any other name is exact. */
// The provenance sidecar of an object (`x.dko.prov.json`: the hash of its sources and the compiler flags) is no input of a key; the object holds only content.
// Nor is its names sidecar (`x.dko.names.json`: the compiler's names of a canonical Rust object), nor its origin note (`x.dko.origin.json`: from which
// sources the file on disk was built, tied to the file's own hash).
const NOT_BUILD_NAMES = ['*.md', 'surface.toml', '*.dko.prov.json', '*.dko.names.json', '*.dko.origin.json'];

/** Markdown and service surface baselines (surface.toml): no build reads them. */
export const notBuildFiles = (prefix) => NOT_BUILD_NAMES.map((name) => `!${prefix}/**/${name}`);

/** True when the path names a file that no build reads (the same list as `notBuildFiles`). */
export const isNotBuildFile = (path) => {
  const base = path.slice(path.lastIndexOf('/') + 1);
  return NOT_BUILD_NAMES.some((name) => (name.startsWith('*') ? base.endsWith(name.slice(1)) : base === name));
};

/** Markdown (guides, READMEs, generated register tables), Nx project files (a target edit changes the task's own hash) and service surface baselines (surface.toml). */
// Nx applies a `{workspaceRoot}` exclusion only to `{workspaceRoot}` globs: the files of a project and of its dependencies (`production`,
// `^production`) are cut by `{projectRoot}` globs, of which nx.json's `production` already leaves out tests, Markdown and test names.
export const NOT_DOCS_OR_CONFIG = [...notBuildFiles('{workspaceRoot}'), '!{workspaceRoot}/**/project.json'];

/** Test sources by name, in any project: `tests.rs`, `tests_*.rs`, `*_tests.rs`, `fake_*.rs`, which sit behind `#[cfg(test)]`
 * (`node tools/nx/test-source.mjs --check`). Safe for a suite that reads the data files of a project's `tests/` directory. */
export const NOT_TEST_NAMES = testSourceGlobs(TEST_ROOTS).filter((g) => !g.includes('/tests/**'));

/** A build input list leaves out the test directories as well (the `tests` entry of config/test-source-patterns.json). */
export const NOT_BUILD_INPUTS = [...testSourceGlobs(TEST_ROOTS), ...NOT_DOCS_OR_CONFIG];

/** The key files `patchkit:cli` writes beside the binary (one per device, the narrow key of a live device test). No build reads them. */
export const PATCHKIT_KEY_FILES = 'dist/bytes/patchkit-test-*.key';

/**
 * The outputs of the tasks a build runs after (the patchkit binary, the objects it reads, the packs): every output but the key files. A task
 * that runs the patchkit binary hashes the binary and what it reads, not the sources the binary was built from: a rebuild that writes the
 * same bytes leaves the key alone, and a changed binary moves every build. The key files are outputs of the same `patchkit:cli` task and
 * hold the source list of the patchkit build, so `**\/*` would move every build on a comment in a host-only file. An output that a build
 * reads and no pattern here names cannot be missed: the pattern is "everything" but the key files.
 */
export const BUILD_DEP_OUTPUTS = { dependentTasksOutputFiles: `!${PATCHKIT_KEY_FILES}`, transitive: true };

/** A suite that reads the data of a project's `tests/` directory leaves out the names, the Markdown and the project files. */
export const NOT_SUITE_INPUTS = [...NOT_TEST_NAMES, ...NOT_DOCS_OR_CONFIG];

/** The named input of the files of a project that a build can read: `production` (nx.json: no tests, Markdown or test names) without the
 * Nx project file. A project config cuts the files of a project and of the projects it lists (`{ input, projects }`, `^input`) only
 * through the named input of that project, so every project that a build can reach defines it (tools/nx/modules.mjs, tools/nx/plugins/cargo-crates.mjs). */
export const BUILD_SOURCES = 'buildSources';
export const buildSourcesInput = { namedInputs: { [BUILD_SOURCES]: ['production', '!{projectRoot}/project.json'] } };

/** The same for the files of the project that owns the target (`{projectRoot}/**` inputs of the rig suites): Markdown, Nx project files, surface.toml. */
export const NOT_PROJECT_DOCS_OR_CONFIG = [...notBuildFiles('{projectRoot}'), '!{projectRoot}/project.json'];
