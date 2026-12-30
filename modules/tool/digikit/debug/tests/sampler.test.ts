// The sampler of digikit/debug on the host: its owner, PIT1 and the table over fakes of the device, driven through PROFILE_STATE and
// PROFILE_READ. The handler itself runs on the ColdFire decoder (packages/patchkit/tests/sampler_handler.rs).
import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';
import { debugSources } from './debug-host.ts';
import { replyBytes, unpack } from './debug-reply.ts';

const SRC = 'modules/tool/digikit/debug/src/c';
const T = 60_000;
const run = (lines: string[]) =>
  buildCHarness({ sources: debugSources(), includes: [SRC, 'sdk/include'], warnings: [], optimize: '-O1' })
    .run({ input: lines, timeoutMs: T })
    .lines.slice(2);

const hex = (value: number, bytes: number) => value.toString(16).padStart(bytes * 2, '0');
const start = (rate: number) => `cmd 30 05${hex(rate, 2)}`;
const STOP = 'cmd 30 06';
const STATE = 'cmd 30 07';
const read = (after: number, first = 0) => `cmd 31 ${hex(after, 4)}${hex(first, 2)}`;

const [OFF, RUNNING, LAPSED, LOST] = [0, 1, 2, 3];
/** version, state, rate, window */
const state = (reply: string) => unpack('BBHI', replyBytes(reply)).slice(1);
function page(reply: string) {
  const bytes = replyBytes(reply);
  const [, status, , window, taken, idle, handler, outside, dropped, rows = 0, first] = unpack('BBHI5I2H', bytes);
  const list = [];
  for (let at = 32; at < bytes.length; at += 8) list.push(unpack('2I', bytes, at));
  return { status, window, taken, idle, handler, outside, dropped, rows, first, list };
}
const code = (reply: string) => Number(reply.split(' ')[1]);
const IDLE_CHIP = 'chip vector=40001252 pcsr=0 pmr=83 icr=0 masked=1 clockoff=1 blocks=0 warnings=0 bank=0';

test('off reads and writes nothing, and stop with no run writes nothing', () => {
  const out = run(['modtick', STATE, STOP, read(0), 'writes', 'fini']);
  expect(state(out[0]!)).toEqual([OFF, 0, 0]);
  expect(page(out[2]!)).toMatchObject({ status: OFF, rows: 0, list: [] });
  expect(out[3]).toBe('writes');
}, T);

test('a start unmasks last, a stop masks first and gives everything back as found', () => {
  const out = run([start(1000), 'writes', 'chip', STOP, 'writes', 'chip']);
  expect(state(out[0]!)).toEqual([RUNNING, 1000, 0]);
  // the clock, masked, our handler, level 6, the period, the timer, unmasked
  expect(out[1]).toMatch(
    /^writes clockoff=0 masked=1 vector=47000000 icr=6 pmr=[0-9a-f]+ pcsr=50f masked=0$/,
  );
  expect(out[2]).toContain('masked=0 clockoff=0 blocks=1 warnings=0 bank=1');
  expect(state(out[3]!)).toEqual([OFF, 0, 0]);
  // masked, the timer stopped, its flag cleared, the firmware's word, the rest
  expect(out[4]).toBe('writes masked=1 pcsr=0 pcsr=4 vector=40001252 icr=0 pmr=83 clockoff=1');
  expect(out[5]).toBe(IDLE_CHIP);
}, T);

test('a start is refused when the vector is not the firmware’s, the timer runs, memory is out or the rate is wrong', () => {
  const out = run([
    'vector 40009999',
    start(1000),
    'vector 40001252',
    'pcsr 1',
    start(1000),
    'pcsr 0',
    'nomem 1',
    start(1000),
    'nomem 0',
    start(99),
    start(4001),
    'chip',
  ]);
  expect(out.slice(0, -1).map(code)).toEqual([-12, -12, -8, -60, -60]);
  expect(out.at(-1)).toBe(IDLE_CHIP);
}, T);

test('a window holds the samples since the one before, idle and outside in no row, the same for a repeat', () => {
  const out = run([
    start(4000),
    'idleat 40002000',
    'sample 40000100 0 7',
    'sample 40000200 1 2',
    'sample 40002000 0 5',
    'sample 80000000 0 1',
    read(0),
    'sample 40000300 0 1',
    read(0),
    read(1),
  ]);
  const window = {
    status: RUNNING,
    window: 1,
    taken: 15,
    idle: 5,
    handler: 2,
    outside: 1,
    dropped: 0,
    rows: 2,
    list: [
      [0x40000100, 7],
      [0x40000200, 2],
    ],
  };
  expect(page(out[1]!)).toMatchObject(window);
  expect(page(out[2]!)).toMatchObject(window);
  expect(page(out[3]!)).toMatchObject({ window: 2, taken: 1, list: [[0x40000300, 1]] });
}, T);

test('a long window is read in pages', () => {
  const out = run([start(1000), 'many 200', read(0), read(0, 105), read(0, 200)]);
  expect(page(out[1]!)).toMatchObject({ rows: 200, first: 0 });
  expect(page(out[1]!).list).toHaveLength(105);
  expect(page(out[2]!).list).toHaveLength(95);
  expect(page(out[3]!).list).toHaveLength(0);
}, T);

test('a run that nothing asks ends after 5 seconds; a read keeps it', () => {
  const out = run([
    start(1000),
    'clock 7000',
    read(0),
    'clock 14499',
    'modtick',
    'chip',
    'clock 14500',
    'modtick',
    'chip',
    STATE,
  ]);
  expect(out[2]).toContain('blocks=1');
  expect(out[3]).toBe(IDLE_CHIP);
  expect(state(out[4]!)).toEqual([LAPSED, 0, 1]);
}, T);

test('a vector that another took is left, the source stays masked, the timer stops and the module says it', () => {
  const out = run([start(1000), 'vector 40009999', 'writes', STATE, 'writes', 'chip']);
  expect(state(out[2]!)).toEqual([LOST, 0, 0]);
  expect(out[3]).toBe('writes masked=1 pcsr=0 pcsr=4 icr=0 pmr=83 clockoff=1');
  expect(out[4]).toBe(
    'chip vector=40009999 pcsr=0 pmr=83 icr=0 masked=1 clockoff=1 blocks=0 warnings=1 bank=0',
  );
}, T);

test('the unload of the module stops the run', () => {
  const out = run([start(1000), 'fini', 'chip']);
  expect(out.at(-1)).toBe(IDLE_CHIP);
}, T);

test('a full table is closed in steps: the number and the rows change at the last one', () => {
  const out = run([start(4000), 'many 700', read(0), read(0), read(0), read(0, 650)]);
  expect(page(out[1]!)).toMatchObject({ window: 0, rows: 0, list: [] });
  expect(page(out[2]!)).toMatchObject({ window: 0, rows: 0 });
  expect(page(out[3]!)).toMatchObject({ window: 1, taken: 700, rows: 700 });
  expect(page(out[4]!).list).toHaveLength(50);
}, T);

test('a window number from before a reload closes nothing', () => {
  const out = run([start(1000), 'sample 40000100 0 3', read(500), read(500), read(0)]);
  expect(page(out[1]!)).toMatchObject({ window: 0, taken: 0 });
  expect(page(out[2]!)).toMatchObject({ window: 0, taken: 0 });
  expect(page(out[3]!)).toMatchObject({ window: 1, taken: 3 });
}, T);

test('a late request finds the run lapsed, with no UI pass', () => {
  const out = run([start(1000), 'clock 7500', STATE, 'chip']);
  expect(state(out[1]!)).toEqual([LAPSED, 0, 0]);
  expect(out.at(-1)).toBe(IDLE_CHIP);
}, T);

test('the samples left before the handler stops the timer start again with a request and follow the rate', () => {
  const out = run([start(1000), 'left', start(4000), 'left']);
  expect([out[1], out[3]]).toEqual(['left 6000', 'left 24000']);
}, T);
