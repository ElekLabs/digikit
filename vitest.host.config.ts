import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import solid from 'vite-plugin-solid';
import { configDefaults, defineConfig } from 'vitest/config';
// The Nx test-host targets read this file; host tests are device-free.

const root = fileURLToPath(new URL('.', import.meta.url));

// One file per Vitest project in vitest.host/NAME.json. A project's Nx target lists its own file as an input,
// so adding a project changes only that project's key; this file is an input of every host test.
const projects: {
  name: string;
  dir: string;
  include: string;
  exclude?: string[];
  conditions?: string[];
  alias?: Record<string, string>;
  testTimeout?: number;
  hookTimeout?: number;
  readAudit?: boolean;
}[] = readdirSync(join(root, 'vitest.host'))
  .filter((f) => f.endsWith('.json'))
  .sort()
  .map((f) => JSON.parse(readFileSync(join(root, 'vitest.host', f), 'utf8')));

export default defineConfig({
  root,
  test: {
    maxWorkers: 1,
    // A gate run (DIGI_TRACE_DIR) keeps the per-test timings: <trace dir>/junit/vitest-host-<pid>.xml (docs/TESTING.md "Per-test timings").
    ...(process.env.DIGI_TRACE_DIR
      ? {
          reporters: [
            'default',
            ['junit', { outputFile: `${process.env.DIGI_TRACE_DIR}/junit/vitest-host-${process.pid}.xml` }],
          ],
        }
      : {}),
    // desktop-host: the Solid client build (the server build runs no effects), for the tests of reactive code
    projects: projects.map(
      (p: {
        name: string;
        dir: string;
        include: string;
        exclude?: string[];
        conditions?: string[];
        solid?: boolean;
        alias?: Record<string, string>;
        testTimeout?: number;
        hookTimeout?: number;
        readAudit?: boolean;
      }) => ({
        // desktop-host compiles the .tsx files its tests render (a page, a view) with Solid.
        ...(p.solid ? { plugins: [solid()] } : {}),
        // Module tests reach workspace packages by path.
        resolve: {
          alias: {
            '@digi/dkbs': fileURLToPath(new URL('packages/dkbs/src/index.ts', import.meta.url)),
            '@digi/signal': fileURLToPath(new URL('packages/signal/src/index.ts', import.meta.url)),
            '@digi/target': fileURLToPath(new URL('packages/target/src/index.ts', import.meta.url)),
            '@digi/dkglyph/build': fileURLToPath(new URL('packages/dkglyph/src/build.ts', import.meta.url)),
            '@digi/dkglyph': fileURLToPath(new URL('packages/dkglyph/src/index.ts', import.meta.url)),
            '@digi/test-support/c-harness': fileURLToPath(
              new URL('packages/test-support/src/c-harness.ts', import.meta.url),
            ),
            '@digi/sharc-rig-kit/suite': fileURLToPath(new URL('packages/sharc-rig-kit/src/suite.ts', import.meta.url)),
            '@digi/sharc-rig-kit': fileURLToPath(new URL('packages/sharc-rig-kit/src/index.ts', import.meta.url)),
            // the aliases of the project's tsconfig (paths), relative to the repository root
            ...Object.fromEntries(
              Object.entries(p.alias ?? {}).map(([k, v]) => [k, fileURLToPath(new URL(v, import.meta.url))]),
            ),
          },
          ...(p.conditions ? { conditions: p.conditions } : {}),
        },
        ...(p.conditions ? { ssr: { resolve: { conditions: p.conditions } } } : {}),
        test: {
          ...(p.conditions ? { server: { deps: { inline: ['solid-js'] } } } : {}),
          name: p.name,
          // the read audit (docs/TESTING.md "Read audit") records the reads of the projects that opt in and only when DIGI_READ_AUDIT is set
          ...(p.readAudit && process.env.DIGI_READ_AUDIT
            ? { setupFiles: [fileURLToPath(new URL('tests/regression/read-audit-setup.ts', import.meta.url))] }
            : {}),
          // the Solid plugin defaults tests to jsdom; a test that needs a DOM names happy-dom in its own docblock
          ...(p.solid ? { environment: 'node' } : {}),
          root: fileURLToPath(new URL(p.dir, import.meta.url)),
          include: [p.include],
          // A contract test runs once, in the `contract` project (vitest.host/contract.json), wherever it sits.
          exclude: [
            ...configDefaults.exclude,
            '**/*.device.test.ts',
            ...(p.name === 'contract' ? [] : ['**/*.contract.test.ts']),
            ...(p.exclude ?? []),
          ],
          // Unit projects keep the 5 s default. An integration project (real packing, simulations, wasm) names a hang guard
          // in its JSON: real work under machine load, a hang guard, not a speed assertion. Its hooks get the same limit unless it names a hookTimeout.
          testTimeout: p.testTimeout ?? 5000,
          ...((p.hookTimeout ?? p.testTimeout) ? { hookTimeout: p.hookTimeout ?? p.testTimeout } : {}),
        },
      }),
    ),
  },
});
