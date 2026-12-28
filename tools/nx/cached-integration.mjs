// The integration targets that are cached: what the key of one holds besides the sources its uncached form selects on. The list was
// proved by a log of every file the tests and their child programs open (docs/TESTING.md "Nx cache"); a crate without an entry
// stays uncached. `dependsOn` builds what the tests read and git does not hold, so that the key holds its bytes.
export const CACHED_INTEGRATION = {
  patchkit: {
    dependsOn: [
      // the core objects the tests link and apply (docs/LAYOUT.md "The objects store")
      { projects: ['core/*', 'core/services/*'], target: 'build-objects' },
      // format_v4 decodes a packed header with patchkit.wasm
      { projects: ['patchkit'], target: 'wasm' },
    ],
    inputs: [
      // what the tests' module builds compile and the installed compiler (nx.json)
      'moduleBuildSources',
      'm68kToolchain',
      '{workspaceRoot}/packages/patchkit/tests/fixtures/**/*',
      // node: the glyph render (dkglyph) and the wasm decode of format_v4
      '{workspaceRoot}/packages/dkglyph/{package.json,cli/**/*,src/**/*}',
      '{workspaceRoot}/packages/workbench-core/{package.json,src/modules/**/*.ts}',
      '{workspaceRoot}/tests/format-v4/**/*',
      { runtime: 'node tools/nx/package-slice.mjs package.json' },
      'jsToolchain',
      { dependentTasksOutputFiles: '**/build/*.dko.json' },
      { dependentTasksOutputFiles: 'apps/web/public/patchkit.wasm' },
      '{workspaceRoot}/mise.toml',
      // the stock images (the tests skip without them), the module root and binary overrides, the ISR replay image a developer names
      { runtime: 'node tools/nx/firmware-hash.mjs --stock --overrides $DIGI_STORAGE_FAULT_ISR_SYX' },
      { env: 'DIGI_FIRMWARE_DIR' },
      { env: 'DIGI_STORAGE_FAULT_ISR_SYX' },
      { env: 'DIGI_OBJECT_STORE' },
      { env: 'DIGI_OBJECT_REMOTE' },
      { env: 'UPDATE_VECTORS' },
      // the host C compiler of the glyph and wire harnesses
      { runtime: 'cc --version' },
    ],
  },
};
