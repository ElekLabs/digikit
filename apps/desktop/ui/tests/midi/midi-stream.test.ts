// The outgoing stream (apps/desktop/ui/src/midi/midi-stream.ts): coalescing, rate, order and what the bytes are.
import { expect, test } from 'vitest';
import { createMidiStream, KNOB_INTERVAL_MS, type MidiEvent } from '../../src/midi/midi-stream';
import { fakeClock, settle } from './fake-clock';

function rig(send: (bytes: number[]) => Promise<void> = async () => {}) {
  const sent: number[][] = [];
  const errors: string[] = [];
  const time = fakeClock();
  const stream = createMidiStream({
    sink: {
      async send(bytes) {
        await send([...bytes]);
        sent.push([...bytes]);
      },
    },
    sent: () => {},
    failed: (error) => errors.push(String(error)),
    recovered: () => {},
    clock: time.clock,
  });
  return { stream, sent, errors, advance: time.advance };
}
const cc = (knob: number, value: number, number = 74 + knob): MidiEvent => ({
  kind: 'knob',
  knob,
  channel: 2,
  address: { kind: 'cc', number },
  value,
});

test('a fast drag sends the first value at once, then the latest at the bounded rate, and always the last one', async () => {
  const { stream, sent, advance } = rig();
  stream.push(cc(0, 1));
  await settle();
  for (let value = 2; value <= 100; value++) stream.push(cc(0, value));
  await settle();
  expect(sent).toEqual([[0xb1, 74, 1]]);
  await advance(KNOB_INTERVAL_MS);
  expect(sent).toEqual([
    [0xb1, 74, 1],
    [0xb1, 74, 100],
  ]);
  await advance(10 * KNOB_INTERVAL_MS);
  expect(sent).toHaveLength(2);
});

test('an NRPN goes out complete, the other knob after it', async () => {
  const { stream, sent } = rig();
  stream.push({ kind: 'knob', knob: 6, channel: 1, address: { kind: 'nrpn', msb: 1, lsb: 20 }, value: 127 });
  stream.push(cc(0, 3));
  await settle();
  await settle();
  expect(sent[0]).toEqual([0xb0, 99, 1]);
  expect(sent.slice(1, 4)).toEqual([
    [0xb0, 98, 20],
    [0xb0, 6, 127],
    [0xb0, 38, 127],
  ]);
});

test('a note does not wait for the knob rate, and no knob value moves past it', async () => {
  const { stream, sent } = rig();
  stream.push(cc(0, 1));
  await settle();
  stream.push(cc(0, 2));
  stream.push({ kind: 'note', channel: 1, key: 48, on: true });
  stream.push(cc(0, 3));
  stream.push(cc(0, 4));
  await settle();
  expect(sent.slice(1)).toEqual([
    [0xb1, 74, 2],
    [0x90, 48, 100],
  ]);
});

test('a send that fails is reported and what follows still goes out', async () => {
  const { stream, sent, errors } = rig(async (bytes) => {
    if (bytes[0] === 0x90) throw new Error('wedged');
  });
  stream.push({ kind: 'note', channel: 1, key: 48, on: true });
  stream.push({ kind: 'note', channel: 1, key: 48, on: false });
  await settle();
  expect(errors).toEqual(['Error: wedged']);
  expect(sent).toEqual([[0x80, 48, 0]]);
});

test('dropping the knobs keeps the note offs', async () => {
  let open = () => {};
  const gate = new Promise<void>((resolve) => (open = resolve));
  const { stream, sent, advance } = rig(() => gate);
  stream.push({ kind: 'note', channel: 1, key: 48, on: true });
  stream.push(cc(0, 5));
  stream.push({ kind: 'note', channel: 1, key: 48, on: false });
  stream.dropKnobs();
  open();
  await settle();
  await advance(KNOB_INTERVAL_MS);
  expect(sent).toEqual([
    [0x90, 48, 100],
    [0x80, 48, 0],
  ]);
});
