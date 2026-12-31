// The integration targets that are cached: what the key of one holds besides the sources its uncached form selects on. The list was
// proved by a log of every file the tests and their child programs open (docs/TESTING.md "Nx cache"); a crate without an entry
// stays uncached. `dependsOn` builds what the tests read and git does not hold, so that the key holds its bytes.
export const CACHED_INTEGRATION = {
  patchkit: {
    // a test that lacks an input fails instead of skipping: no skipped run is stored as a pass (patchkit's test_input)
    env: { DIGI_REQUIRE_INPUTS: '1' },
    dependsOn: [
      // the core objects the tests link and apply (docs/LAYOUT.md "The objects store")
      { projects: ['core/*', 'core/services/*'], target: 'build-objects' },
      // artifact_format_v4 decodes a packed header with patchkit.wasm
      { projects: ['patchkit'], target: 'wasm' },
    ],
    inputs: [
      // what the tests' module builds compile and the installed compiler (nx.json)
      'moduleBuildSources',
      'coldfireToolchain',
      '{workspaceRoot}/packages/patchkit/tests/fixtures/**/*',
      '{workspaceRoot}/devices/**/*',
      // node: the glyph render (dkglyph) and the wasm decode of artifact_format_v4
      '{workspaceRoot}/packages/dkglyph/{package.json,cli/**/*,src/**/*}',
      '{workspaceRoot}/packages/workbench-core/{package.json,src/modules/**/*.ts}',
      '{workspaceRoot}/tests/format-v4/**/*',
      { runtime: 'node tools/nx/package-slice.mjs package.json' },
      'jsToolchain',
      { dependentTasksOutputFiles: '**/build/*.dko.json' },
      { dependentTasksOutputFiles: 'apps/web/public/patchkit.wasm' },
      '{workspaceRoot}/mise.toml',
      // the stock images and the module root and binary overrides
      { runtime: 'node tools/nx/firmware-hash.mjs --stock --overrides' },
      // every variable the tests and the crates they compile read
      { runtime: 'node tools/nx/env-reads.mjs --crate patchkit' },
      // the host C compiler of the glyph and wire harnesses
      { runtime: 'cc --version' },
    ],
  },
};

/**
 * A cached integration target of crate `name`, with the crate's `inputs` and `env` and those of its entry above. `tests`: the
 * cargo selection of its test binaries; `label` names its test report. `cachedTests` builds a cached Rust test target (cargo.mjs).
 */
export const cachedIntegration = (name, { rust, cachedTests, inputs, env, tests, label }) => {
  const entry = CACHED_INTEGRATION[name];
  return {
    ...cachedTests(
      name,
      `node tools/nx/junit-archive.mjs ${name}-${label} target -- rustup run ${rust} cargo nextest run -p ${name} ${tests} --release --locked --offline --target-dir dist/cargo-tests && node tools/nx/cargo-depfiles.mjs tests ${name}`,
      [...inputs, ...entry.inputs],
      { ...env, ...entry.env },
    ),
    dependsOn: entry.dependsOn,
  };
};
