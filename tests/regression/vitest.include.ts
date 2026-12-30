// The test files each Vitest project of vitest.config.ts runs. Not an input of the device test keys (tools/nx/device-test-keys.mjs): a device test names its file.
// The gate projects that run a project whole (packages/emulator/tests/firmware: stock, fx-dn2, fx-dt2) key on their own list (`node tools/nx/include-list.mjs NAME`, a runtime input of
// their project.json): an edit of one list re-keys that project and no other.
export const include = {
  stock: ['dt2/**/*.test.ts'],
  runtime: [
    '../../{modules,packages,runtime,services}/**/tests/**/*.device.test.ts',
    // the fixture modules' own device tests (the design-stories viewer)
    '../../tests/fixtures/modules/**/tests/**/*.device.test.ts',
  ],
  // Named sampler and DSP proofs (tests/regression/runtime/*.test.ts). Not part of `runtime`: run one by name,
  // `pnpm exec vitest run --project proofs runtime/FILE.test.ts`. New device tests live in their module (`*.device.test.ts`).
  proofs: ['runtime/**/*.test.ts'],
  conformance: ['../conformance/**/*.device.test.ts'],
  fxDn2: ['scenarios/fx-send-oracles.test.ts', 'scenarios/fx-track-oracles.test.ts'],
  fxDt2: ['scenarios/fx-send-track-oracles.test.ts'],
};
