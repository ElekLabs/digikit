import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';
import { generatorSources, HOST_INCLUDES, MODULE, TEXT_SOURCE } from './host-c-build.ts';

/** The knob cells of a track's setting and what a new value stores, the title and the row of steps: ranges and feels per cell, choice labels, the range that ends at the track's length, a missing generator, no track. */
test('the device page: its cells, title and row of steps', () => {
  const src = `${MODULE}/src/c`;
  const harness = buildCHarness({
    sources: [`${MODULE}/tests/cells-driver.c`, ...['mantra_cells', 'mantra_steps', 'page_title', 'generators', 'name_hash'].map((f) => `${src}/${f}.c`), ...generatorSources(), TEXT_SOURCE],
    includes: HOST_INCLUDES,
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
