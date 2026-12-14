import { buildCHarness } from '@digi/test-support/c-harness';
import { describe, test } from 'vitest';

const M = 'runtime/platform/input';

const CAPTURE = [`${M}/src/cf/key_subscribers.c`, `${M}/src/cf/key_walk.c`, `${M}/src/cf/key_capture.c`, `${M}/src/cf/key_seams.c`];

test('the key subscribers: slots, refusals, the walk order and the claim (src/cf/key_subscribers.c)', () => {
  buildCHarness({
    sources: [`${M}/tests/key-subscribers-host.c`, ...CAPTURE],
    includes: [`${M}/src`],
  }).run({ timeoutMs: 10_000 });
}, 40_000);

// KeyCapture and the key walk (src/cf/key_capture.c, key_walk.c): the program lists its cases, and each is a test of its own
const capture = buildCHarness({ sources: [`${M}/tests/key-capture-host.c`, ...CAPTURE], includes: [`${M}/src`] });
const cases = capture.run({ args: ['--list'], timeoutMs: 10_000 }).lines;

describe('KeyCapture', () => {
  test.each(cases.map((name) => [name.replaceAll('_', ' '), name]))('%s', (_title, name) => {
    capture.run({ args: [name], timeoutMs: 10_000 });
  });
});
