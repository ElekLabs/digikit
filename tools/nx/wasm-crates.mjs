// The crates tools/nx/wasm.mjs builds for the browser: the one list. wasm.mjs builds them and the `check-wasm` target in the project.json of
// each group's first crate checks them,
// one cargo call per group with the same packages and features, so a crate added here goes into that target too.
// (A module of its own: importing wasm.mjs runs the build.)

// Small wasm32 cdylibs of packages/<name>, named by their folder. patchkit.wasm is the cdylib of the crate patchkit-wasm.
export const WASM_PACKAGE = { patchkit: 'patchkit-wasm' };
export const wasmPackage = (name) => WASM_PACKAGE[name] ?? name;

// One cargo call per group: separate calls give each its own feature set for the crates they share, so each would rebuild them.
export const WASM_PATCHKIT_GROUP = ['patchkit', 'dkupload', 'dksample'];
export const WASM_DKPROF_GROUP = ['dkprof'];

// The browser core. Its coupled build adds these features; they link the generated SHARC core (SHARC_GEN_DIR), which CI lacks.
export const WASM_CORE = 'digi-wasm-core';
export const WASM_CORE_COUPLED_FEATURES = ['sharc', 'fast-wasm'];
