import { DkSession, EmuUsbTransport } from '@digi/dk-session';
import { createMidiStream } from '@digi/workbench-core/midi/midi-stream.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { pollUntil } from '@digi/test-support';
import { expect } from 'vitest';

/** CC 74 is the filter frequency (devices/digitakt-ii.toml); 36 is its word among the sound's parameters, 0x7f00 its default. */
const CC = 74;
const WORD = 36;
/** DT2 1.17: the entries 9 and 8 of the stock MIDI status table (0x4021e67c), its note on and note off handlers. */
const NOTE_ON = 0x40120944;
const NOTE_OFF = 0x40120920;

runtimeTests(
  "the desktop MIDI Controller's stream plays a note and sets the filter of the track on its channel",
  async (rt) => {
    const { session } = rt;
    await expectRuntimeReady(session);
    const mem = memory(session);
    const filter = () => mem.soundParam(0, WORD);
    const failures: unknown[] = [];
    const taken: number[][] = [];
    // the panel's own stream and the link of a session, as the app has it; its waits for the firmware step the paused emulator
    const link = new DkSession(
      new EmuUsbTransport((method, params) => rpc(session, method, params), {
        wait: async (ms) => void (await rt.clock.pause(ms)),
      }),
    );
    const stream = createMidiStream({
      sink: { send: (messages) => link.sendMidi(messages) },
      sent: (bytes) => taken.push([...bytes]),
      failed: (error) => failures.push(error),
      recovered: () => {},
    });
    const reaches = (value: number) =>
      pollUntil(rt.clock, filter, (got) => got === value, { withinMs: 1000, message: `filter word ${value}` });

    await session.client.coverageStart([
      [NOTE_OFF, NOTE_OFF + 2],
      [NOTE_ON, NOTE_ON + 2],
    ]);
    const ran = async () => (await session.client.coverageDump()).hits;
    const runs = (address: number) =>
      pollUntil(rt.clock, ran, (hits) => hits.includes(address), { withinMs: 1000, message: `handler ${address}` });
    expect(await ran()).toEqual([]);
    stream.push({ kind: 'note', channel: 1, key: 60, on: true });
    await runs(NOTE_ON);
    stream.push({ kind: 'note', channel: 1, key: 60, on: false });
    await runs(NOTE_OFF);
    await session.client.coverageStop();

    expect(await filter(), 'the filter is open before any CC').toBe(0x7f00);
    // more than one 64-byte chunk in one call: the firmware takes messages split between two
    for (let value = 0; value < 40; value++) {
      stream.push({ kind: 'raw', bytes: [0xb0, CC, value] });
      stream.push({ kind: 'raw', bytes: [0xc0, 0] });
    }
    await reaches(39 << 8);
    stream.push({ kind: 'knob', knob: 0, channel: 1, address: { kind: 'cc', number: CC }, value: 100 });
    await reaches(100 << 8);

    expect(failures).toEqual([]);
    // the 40 CCs stay apart: a program change stands between each two
    expect(taken).toHaveLength(83);
    expect(taken.at(-1)).toEqual([0xb0, CC, 100]);
    await session.expectNoFault('MIDI from the panel');
  },
  { devices: ['dt2'], dsp: 'zero' },
);
