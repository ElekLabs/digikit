import { fileURLToPath } from 'node:url';
import { configDefaults, defineConfig } from 'vitest/config';
import { include } from './vitest.include.ts';

// Each worker runs one coupled daemon (two cores); the Nx launcher sets REGRESSION_JOBS from its budget.
// stock, runtime and conformance files run in parallel up to maxWorkers; fx-* run one file at a time.
const serial = { fileParallelism: false };

// The one per-test backstop of the device projects, against a livelock. Hang detection is the session's no-progress watchdog
// (DIGI_NO_PROGRESS_POLLS stalled status polls) and the host-process supervisor's backstops; no project sets a tighter limit, so host
// load cannot fail a slow but healthy test or a cold boot in a setup hook (629 s at host load 30).
const deviceBackstop = { testTimeout: 1_800_000, hookTimeout: 1_900_000 };

const at = (p: string) => fileURLToPath(new URL(p, import.meta.url));

// Files under modules/ and tests/conformance/ have no node_modules: resolve the workspace packages here.
const alias = [
  { find: /^@digi\/regression\/(.*)$/, replacement: `${at('.').replace(/\/$/, '')}/$1` },
  {
    find: /^@digi\/test-support\/commit-records$/,
    replacement: at('../../packages/test-support/src/commit-records.ts'),
  },
  { find: /^@digi\/test-support\/device-needs$/, replacement: at('../../packages/test-support/src/device-needs.ts') },
  { find: /^@digi\/test-support\/device$/, replacement: at('../../packages/test-support/src/device/index.ts') },
  { find: /^@digi\/test-support\/device\/(.*)$/, replacement: `${at('../../packages/test-support/src/device')}/$1.ts` },
  { find: /^@digi\/test-support$/, replacement: at('../../packages/test-support/src/index.ts') },
  { find: /^@digi\/control-client$/, replacement: at('../../packages/control-client/src/index.ts') },
  { find: /^@digi\/dkbs$/, replacement: at('../../packages/dkbs/src/index.ts') },
  { find: /^@digi\/module-ui$/, replacement: at('../../packages/module-ui/src/index.ts') },
  { find: /^@digi\/signal$/, replacement: at('../../packages/signal/src/index.ts') },
  { find: /^@digi\/error-text$/, replacement: at('../../packages/error-text/src/index.ts') },
  { find: /^@digi\/workbench-core\/(?!ui\/)(.*)$/, replacement: `${at('../../packages/workbench-core/src')}/$1` },
  { find: /^@digi\/dk-session$/, replacement: at('../../packages/dk-session/src/index.ts') },
  { find: /^@digi\/dk-session\/(.*)$/, replacement: `${at('../../packages/dk-session/src')}/$1.ts` },
];

export default defineConfig({
  root: at('.'),
  resolve: { alias },
  test: {
    // Removes the temp dirs of the file's fixtures after its last test.
    setupFiles: [at('./setup-temp.ts'), at('./read-audit-setup.ts')],
    // Caps the shared pool: workers at once in stock, runtime and conformance.
    maxWorkers: Number(process.env.REGRESSION_JOBS ?? 2),
    // REGRESSION_JUNIT_FILE (verify's failed-unit record) names the report; REGRESSION_JUNIT=1 alone keeps the default.
    reporters: [
      'default',
      // A gate run (DIGI_TRACE_DIR) keeps the timings in <trace dir>/junit/vitest-regression-<pid>.xml.
      ...(process.env.REGRESSION_JUNIT === '1' || process.env.REGRESSION_JUNIT_FILE || process.env.DIGI_TRACE_DIR
        ? [
            [
              'junit',
              {
                outputFile:
                  process.env.REGRESSION_JUNIT_FILE ??
                  (process.env.DIGI_TRACE_DIR
                    ? `${process.env.DIGI_TRACE_DIR}/junit/vitest-regression-${process.pid}.xml`
                    : '../../out/regression/junit.xml'),
              },
            ] as [string, { outputFile: string }],
          ]
        : []),
      // Observe-only per-test records (durations, DSP use): tests.jsonl, see docs/TESTING.md "Machine status".
      at('../../packages/test-support/src/test-events/reporter.ts'),
    ],
    projects: [
      {
        test: {
          name: 'stock',
          include: include.stock,
          ...deviceBackstop,
        },
      },
      {
        test: {
          name: 'runtime',
          include: include.runtime,
          ...deviceBackstop,
        },
      },
      {
        // Named sampler and DSP proofs (tests/regression/runtime/*.test.ts). Not part of `runtime`: run one by name,
        // `pnpm exec vitest run --project proofs runtime/FILE.test.ts`. New device tests live in their module (`*.device.test.ts`).
        test: {
          name: 'proofs',
          include: include.proofs,
          // A contract test sits beside its helper and runs on the host (vitest.host/regression-host.json), never on a device.
          exclude: [...configDefaults.exclude, '**/*.contract.test.ts'],
          ...deviceBackstop,
        },
      },
      {
        test: {
          name: 'conformance',
          include: include.conformance,
          ...deviceBackstop,
        },
      },
      {
        test: {
          name: 'fx-dn2',
          include: include.fxDn2,
          ...serial,
          ...deviceBackstop,
        },
      },
      {
        test: {
          name: 'fx-dt2',
          include: include.fxDt2,
          ...serial,
          ...deviceBackstop,
        },
      },
    ],
  },
});
