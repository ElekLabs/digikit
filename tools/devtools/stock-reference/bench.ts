// One emulator on the stock firmware with the SHARC DSP: the panel, the control changes, the value of a knob and the capture of
// the master output. A bench is used for one knob, so that every knob starts from a fresh boot.
import fs from 'node:fs';
import path from 'node:path';
import { emulatorClock, waitClock } from '../../../packages/test-support/src/emulated-clock.ts';
import { startEmulator, type Emulator } from '../../../packages/test-support/src/device/start-emulator.ts';
import { daemonBinary, FIRMWARE } from '../../../packages/test-support/src/emulator/devices.ts';
import type { Device } from '../../../packages/test-support/src/firmware-inputs.ts';
import { soundObjectAddress } from '../../../tests/regression/runtime/machine-list.ts';
import { emulatorDk } from '../../../tests/regression/runtime/waits.ts';
import { withWaitApi } from '../../../tests/regression/wait-api.ts';
import type { Course } from './course.ts';
import type { Knob, Press } from './knobs.ts';
import { BLOCK, events, midiBytes, PER_MS, triggerBlocks } from './timing.ts';
import { atEnds, followers, halfwords, positions, type Value } from './value.ts';

/** MIDI bytes go one each third of a millisecond: three of them, one control change, each millisecond. */
const BYTE = PER_MS / 3;
/** The bytes from the start of the sound object that hold the knob values: the sound, and the send and master effects after it. */
const VALUE_BYTES = 0x5000;
const PEEK_BYTES = 0x1000;
const FLICK = 32;
const TAIL_MS = 1000;

const code = (encoder: Knob['encoder']) => encoder.charCodeAt(0) - 64;

export type How = 'knob' | 'midi';

export interface Recorded {
  wav: string;
  /** The knob position (0 to 1) in each block; empty when the value cannot be read. */
  positions: number[];
  triggers: number[];
}

export class Bench {
  readonly #emulator: Emulator;
  readonly #device: Device;
  #value: Value | undefined;

  private constructor(emulator: Emulator, device: Device) {
    this.#emulator = emulator;
    this.#device = device;
  }

  static async open(device: Device, runDir: string): Promise<Bench> {
    fs.mkdirSync(runDir, { recursive: true });
    const emulator = await startEmulator(device, {
      firmware: FIRMWARE[device],
      binary: daemonBinary(device),
      dsp: 'sharc',
      autoNo: true,
      runDir,
      scope: 'stock reference',
    });
    const bench = new Bench(emulator, device);
    try {
      await bench.#boot();
    } catch (error) {
      await bench.close();
      throw error;
    }
    return bench;
  }

  async #boot(): Promise<void> {
    await this.#mode('free');
    await this.run(4000);
    await this.press({ key: 'NO' });
    await this.run(800);
  }

  get session() {
    return this.#emulator.session;
  }

  /** The session as the flows of the device tests take it. */
  runtime() {
    const { session } = this;
    return withWaitApi({ session, dk: emulatorDk(session), close: async () => {} });
  }

  close(): Promise<void> {
    return this.#emulator.close();
  }

  #mode(mode: 'free' | 'paused') {
    return this.session.client.call('run.mode', { mode });
  }

  run(ms: number): Promise<void> {
    return waitClock(emulatorClock(this.session), ms);
  }

  async press({ key, held }: Press): Promise<void> {
    const { client } = this.session;
    if (held) await client.inputButton(this.session.key(held), true);
    await this.run(20);
    await client.inputButton(this.session.key(key), true);
    await this.run(40);
    await client.inputButton(this.session.key(key), false);
    await this.run(20);
    if (held) await client.inputButton(this.session.key(held), false);
    await this.run(300);
  }

  async #turn(encoder: Knob['encoder'], detents: number, count: number): Promise<void> {
    for (let i = 0; i < count; i++) {
      await this.session.turn(`ENC ${encoder}`, detents);
      await this.run(12);
    }
    await this.run(300);
  }

  /** Every halfword that may hold a knob's value. */
  async #values(): Promise<Map<number, number>> {
    const sound = await soundObjectAddress(this.runtime(), this.#device, 1);
    const from = (sound & ~3) >>> 0;
    const words: number[] = [];
    for (let at = 0; at < VALUE_BYTES; at += PEEK_BYTES) {
      const read = await this.session.client.call<{ values: number[] }>('mem.cf.peek', {
        addr: from + at,
        words: PEEK_BYTES / 4,
      });
      words.push(...read.values);
    }
    return halfwords(from, words);
  }

  async #read(value: Value): Promise<number> {
    return positions([(await this.session.client.memPeek((value.at & ~3) >>> 0))!], value)[0]!;
  }

  async control(cc: number, value: number): Promise<void> {
    await this.session.client.call('midi.in', { bytes: [0xb0, cc, value] });
    await this.run(100);
  }

  /** Go to the knob's page, make it audible, find the word that holds its value and leave the knob at its start. */
  async choose(knob: Knob): Promise<void> {
    for (const press of knob.page) await this.press(press);
    for (const [cc, value] of knob.before ?? []) await this.control(cc, value);
    if (knob.lower) await this.#turn(knob.lower, -FLICK, 20);
    // from the start of the range, so that the first turn can raise the value
    await this.rewind(knob);
    const before = await this.#values();
    await this.#turn(knob.encoder, 8, 3);
    const up = await this.#values();
    await this.#turn(knob.encoder, -8, 6);
    const down = await this.#values();
    await this.#turn(knob.encoder, FLICK, 20);
    const top = await this.#values();
    await this.rewind(knob);
    this.#value = atEnds(followers(before, up, down), top, await this.#values(), up);
  }

  /** The knob to the start of the course. */
  async rewind(knob: Knob): Promise<void> {
    await this.#turn(knob.encoder, -FLICK, 20);
  }

  /** Whether the control change moves the value of the chosen knob. */
  async follows(knob: Knob): Promise<boolean> {
    if (knob.cc === undefined || !this.#value) return false;
    await this.control(knob.cc, 100);
    const high = await this.#read(this.#value);
    await this.control(knob.cc, 20);
    const low = await this.#read(this.#value);
    await this.control(knob.cc, 0);
    return high > low;
  }

  /** One take: the note sounds, the knob moves on the course (or rests), and the master output is captured. */
  async take(knob: Knob, how: How, course: Course, wav: string): Promise<Recorded> {
    const { client } = this.session;
    const struck = knob.struck ?? false;
    const schedule = events({
      course,
      struck,
      trig: this.session.key('TRIG 1'),
      encoder: how === 'knob' ? code(knob.encoder) : undefined,
    });
    await this.run(TAIL_MS);
    await this.#mode('paused');
    await client.call('pcm.tap', { action: 'capture', path: wav });
    let samples: { values: (number | null)[] }[];
    try {
      await client.call('input.schedule', { events: schedule, from_now: true });
      if (how === 'midi') await client.call('midi.in', { bytes: midiBytes(course, knob.cc!), period: BYTE });
      const at = this.#value ? (this.#value.at & ~3) >>> 0 : 0x4000_0000;
      // the run ends at the last sample: one more than the blocks of the course records the last block
      samples = (await client.memSample([at], BLOCK, course.blocks + 1)).samples;
    } finally {
      await client.call('pcm.tap', { action: 'capture_stop' });
    }
    // the last release
    await client.memSample([0x4000_0000], 60 * PER_MS, 2);
    await this.#mode('free');
    const words = samples.slice(0, course.blocks).map((s) => s.values[0]!);
    return {
      wav: path.basename(wav),
      positions: this.#value ? positions(words, this.#value) : [],
      triggers: triggerBlocks(course, struck),
    };
  }
}
