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
  .toSorted()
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
        // Workspace packages resolve through the tsconfig `paths` of the nearest tsconfig (the one owner of the mappings, shared with tsc and lint).
        resolve: {
          tsconfigPaths: true,
          // runtime-only aliases a tsconfig cannot hold (a file swap), relative to the repository root
          alias: Object.fromEntries(
            Object.entries(p.alias ?? {}).map(([k, v]) => [k, fileURLToPath(new URL(v, import.meta.url))]),
          ),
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
            // a test that needs the stock image says so in its name; CI has none (docs/TESTING.md "Integration tests in CI")
            ...(process.env.CI ? ['**/*.stock.test.ts'] : []),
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
