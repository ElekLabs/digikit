import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';
import { COMPONENT_SOURCES, HOST_INCLUDES, MODULE } from './host-c-build.ts';

/** The device page over fake imports (a view pool, the settings store, the sequencer service, a canvas that counts pixels): open and close, YES, NO, PAGE, a turn that writes the setting, a stale revision, a track that changes between frames, no project, a track another module owns, a missing generator, the steps at 16, 64 and 128, and the keys it does not use. */
test('the device page: input, writes and what it draws', () => {
  const src = `${MODULE}/src/c`;
  const harness = buildCHarness({
    sources: [`${MODULE}/tests/page-driver.c`, ...['mantra_page', 'page_model', 'page_view', 'mantra', 'driven_track', 'generators', 'name_hash', 'track_value', 'track_settings'].map((f) => `${src}/${f}.c`), ...COMPONENT_SOURCES],
    includes: HOST_INCLUDES,
    warnings: ['-Wall', '-Wextra'],
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
