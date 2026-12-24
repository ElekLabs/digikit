import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';
import { generatorSources, HOST_INCLUDES, MODULE, TEXT_SOURCE } from './host-c-build.ts';

/** The knob cells of a track's setting and what a turn stores, over the module's generators and a made-up one with four parameters: cells per generator, choice labels, the range that ends at the track's length, the second page, turns and their ends, a missing generator, no project. */
test('the page model: the cells of a setting and the result of a turn', () => {
  const harness = buildCHarness({
    sources: [`${MODULE}/tests/page-model-driver.c`, `${MODULE}/src/c/page_model.c`, `${MODULE}/src/c/generators.c`, `${MODULE}/src/c/name_hash.c`, ...generatorSources(), TEXT_SOURCE],
    includes: HOST_INCLUDES,
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
