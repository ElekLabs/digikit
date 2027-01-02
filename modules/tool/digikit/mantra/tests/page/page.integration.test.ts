import { expect, test } from 'vitest';
import { buildMantra, TEXT_SOURCES } from '../build-harness.ts';

/** The system package's drawing code: the same C as on the device. */
const COMPONENT_SOURCES = [...['param_row', 'title_bar', 'sub_canvas'].map((n) => `runtime/apps/ui-components/src/${n}.c`), 'sdk/src/ui/page_dots.c', ...TEXT_SOURCES];
/** The real dk_focus code. The target of this test builds `dkrt-focus-host:build`. */
const FOCUS_HOST = 'dist/focus-host/release/libdkrt_focus_host.a';

test.each(['keys', 'edits', 'freeze', 'drawing'])('the device page over the real dk_focus: %s', (part) => {
  const harness = buildMantra({
    driver: `page/mantra_page_${part}-driver.c`,
    folders: ['', 'track', 'passes', 'generator', 'settings', 'page'],
    ownScripts: true,
    sources: [...COMPONENT_SOURCES, FOCUS_HOST],
    options: {
      includes: ['runtime/core/focus/host/include'],
      // A 64-bit host's `Focus` is larger than the 32-bit header reserves, so give it more room.
      defines: ['DK_FOCUS_WORDS=256'],
      warnings: ['-Wall', '-Wextra'],
    },
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
