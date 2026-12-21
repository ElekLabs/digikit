import { buildCHarness } from '@digi/test-support/c-harness';
import { test } from 'vitest';

const panel = buildCHarness({
  sources: ['runtime/platform/tool-view/tests/leds-host.c'],
  includes: ['ports/bindings/include', 'runtime/core/include'],
});

test.each(['record', 'tracks', 'sequencer', 'preemption'])('temporary panel lighting: %s', (scenario) => {
  panel.run({ args: [scenario] });
});
