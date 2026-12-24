import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';
import { HOST_INCLUDES, MODULE, TEXT_SOURCE } from './host-c-build.ts';

/** The drawing the system package serves to the page: the same C the device draws with. */
const COMPONENT_SOURCES = [...['param_row', 'title_bar', 'page_dots', 'sub_canvas'].map((n) => `runtime/apps/ui-components/src/${n}.c`), TEXT_SOURCE];
/** The real dk_focus glue: built by `dkrt-focus-host:build`, which this test's target depends on. */
const FOCUS_HOST = 'dist/focus-host/release/libdkrt_focus_host.a';

/** The device page over the real dk_focus and fake imports (a view pool, the settings store, the sequencer service, a canvas that counts pixels): open and close, YES, NO, PAGE, a turn that writes the setting, the value shown after it, a stale revision, a track that changes between frames, no project, a track another module owns, a missing generator, the steps at 16, 64 and 128, and the keys it does not use. */
test('the device page: input, writes and what it draws', () => {
  const src = `${MODULE}/src/c`;
  const harness = buildCHarness({
    sources: [
      `${MODULE}/tests/page-driver.c`,
      ...['mantra_page', 'mantra_cells', 'mantra_steps', 'page_title', 'mantra', 'driven_track', 'generators', 'name_hash', 'track_value', 'track_settings'].map((f) => `${src}/${f}.c`),
      ...COMPONENT_SOURCES,
      FOCUS_HOST,
    ],
    includes: [...HOST_INCLUDES, 'runtime/core/focus/host/include'],
    // a 64-bit host's `Focus` is larger than the words the generated header reserves for the 32-bit targets: give `dk_focus` room for it
    defines: ['DK_UI_GEN_FOCUS_WORDS_H', 'DK_FOCUS_WORDS=256'],
    warnings: ['-Wall', '-Wextra'],
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
