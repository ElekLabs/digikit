// core/dsp-link, what the ColdFire keeps of the DSP's replies (beat.c, table.c, ask.c): the block count rebuilt from the four bits of each
// record, a fault table that is not known once it stops coming, and the request after a fault, counted only on the frames that carry it.
import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';

const LINK = 'runtime/platform/dsp-link';
const harness = () =>
  buildCHarness({ sources: [`${LINK}/tests/reply-state-host.c`], includes: [`${LINK}/src/cf`, 'sdk/include'], warnings: [], optimize: '-O1' });
const run = (lines: string[]) => harness().run({ input: lines, timeoutMs: 60_000 }).lines;

/** A status halfword: faults and beat in the high byte, the `who` byte low. */
const status = (beat: number, faults = 0, who = 0) => (((faults << 4) | (beat & 0xf)) << 8 | who).toString(16);

test('the block count goes up across the wrap of its bits, and back when the two records of a stopped DSP alternate', () => {
  const lines = [`beat ${status(0)}`, ...[14, 15, 0, 1, 0, 1].map((b) => `beat ${status(b)}`)];
  expect(run(lines)).toEqual(['0 0', '1 14', '1 15', '1 16', '1 17', '1 16', '1 17']);
});

test('a fault count that rose asks for 2 s of tables, counted down only by the frames that ask', () => {
  const lines = [`fault ${status(1)}`, `fault ${status(2, 1)}`, `fault ${status(3, 1)}`, 'sent 2999', 'sent 1', `fault ${status(4, 1)}`, `fault ${status(5, 2)}`];
  expect(run(lines)).toEqual(['0', '1', '1', '1 1', '0 1', '0', '1']);
});

test('the table is not known before it came and after it stopped coming, never zero', () => {
  expect(run(['read e', 'table e 1234', 'read e', 'read d', 'none 7', 'read e', 'none 1', 'read e'])).toEqual([
    'ffffffff',
    'ok',
    '1234',
    '0',
    'ok',
    '1234',
    'ok',
    'ffffffff',
  ]);
});

test('the fault count wraps in its four bits, so a fault past 15 asks again', () => {
  // two modules of 8 faults each fill the count; the next faults show as 0 and then 1
  const lines = [`fault ${status(1, 15)}`, 'sent 3000', `fault ${status(2, 15)}`, `fault ${status(3, 0)}`, 'sent 3000', `fault ${status(4, 1)}`];
  expect(run(lines)).toEqual(['1', '0 1', '0', '1', '0 1', '1']);
});
