// The outgoing MIDI stream (src/midi): merging, rate, order, the outside NRPN selection, waiting for the receiver and what the bytes are.
import { expect, test } from 'vitest';
import { createEmuMidiSink, TAKEN_POLLS, TAKEN_POLL_MS } from '../src/midi/emu-midi-sink.ts';
import { createMidiStream, KNOB_INTERVAL_MS, type MidiEvent } from '../src/midi/midi-stream.ts';
import { fakeClock, settle } from './fake-clock.ts';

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
  const { stream, sent, advance } = rig();
  stream.push({ kind: 'knob', knob: 6, channel: 1, address: { kind: 'nrpn', msb: 1, lsb: 20 }, value: 127 });
  stream.push(cc(0, 3));
  await settle();
  await advance(KNOB_INTERVAL_MS);
  expect(sent.flat()).toEqual([0xb0, 99, 1, 0xb0, 98, 20, 0xb0, 6, 127, 0xb0, 38, 127, 0xb1, 74, 3]);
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
  expect(sent.slice(1)).toEqual([[0xb1, 74, 2, 0x90, 48, 100]]);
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

const raw = (...bytes: number[]): MidiEvent => ({ kind: 'raw', bytes });
/** A receiver that takes nothing until `take`. */
function slow() {
  let take = () => {};
  const gate = new Promise<void>((resolve) => (take = resolve));
  return { ...rig(() => gate), take };
}

test('while the receiver is busy what comes waits and goes out in one call, the continuous values merged', async () => {
  const { stream, sent, take } = slow();
  stream.push(raw(0x90, 60, 1));
  for (let value = 0; value < 100; value++) {
    stream.push(raw(0xe0, 0, value));
    stream.push(raw(0xd0, value));
    stream.push(raw(0xb0, 1, value));
    stream.push(raw(0xb1, 1, value));
  }
  stream.push(raw(0x80, 60, 0));
  // across a note nothing is merged, and a pedal is never merged
  stream.push(raw(0xb0, 1, 5));
  stream.push(raw(0xb0, 64, 127));
  stream.push(raw(0xb0, 64, 0));
  take();
  await settle();
  expect(sent).toEqual([
    [0x90, 60, 1],
    [0xe0, 0, 99, 0xd0, 99, 0xb0, 1, 99, 0xb1, 1, 99, 0x80, 60, 0, 0xb0, 1, 5, 0xb0, 64, 127, 0xb0, 64, 0],
  ]);
});

test("a knob's NRPN between an outside selection and its data entry does not take the data", async () => {
  const { stream, sent } = rig();
  const knob: MidiEvent = { kind: 'knob', knob: 6, channel: 1, address: { kind: 'nrpn', msb: 1, lsb: 20 }, value: 0 };
  stream.push(raw(0xb0, 99, 2));
  stream.push(raw(0xb0, 98, 3));
  await settle();
  stream.push(knob);
  await settle();
  await settle();
  sent.length = 0;
  stream.push(raw(0xb0, 6, 10));
  await settle();
  stream.push(raw(0xb0, 38, 11));
  // another channel lost nothing
  stream.push(raw(0xb1, 6, 1));
  await settle();
  expect(sent.flat()).toEqual([0xb0, 99, 2, 0xb0, 98, 3, 0xb0, 6, 10, 0xb0, 38, 11, 0xb1, 6, 1]);
});

test('the emulator sink ends a send when the firmware has taken it, and gives up on a queue that does not move', async () => {
  const time = fakeClock();
  let left = 2;
  const calls: string[] = [];
  const sink = createEmuMidiSink(async <T>(_method: string, params?: Record<string, unknown>) => {
    const bytes = String(params?.bytes);
    calls.push(bytes);
    return { queued: bytes ? 1 : left } as T;
  }, time.clock);
  let done = false;
  void sink.send(Uint8Array.of(0xfa)).then(() => (done = true));
  await settle();
  await time.advance(TAKEN_POLL_MS);
  expect(done).toBe(false);
  left = 0;
  await time.advance(TAKEN_POLL_MS);
  expect(done).toBe(true);
  expect(calls).toEqual(['fa', '', '', '']);
  left = 1;
  done = false;
  void sink.send(Uint8Array.of(0xfc)).then(() => (done = true));
  await settle();
  for (let poll = 0; poll < TAKEN_POLLS; poll++) await time.advance(TAKEN_POLL_MS);
  expect(done).toBe(true);
});
