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

/** 132 000 emulator instructions a millisecond of emulated time; a DSP block of 32 samples is 2/3 ms. */
const PER_MS = 132_000;
const BLOCK = 88_000;
/** MIDI bytes go one each third of a millisecond: three of them, one control change, each millisecond. */
const BYTE = PER_MS / 3;
/** A byte the firmware ignores (active sensing), for the time between two control changes. */
const IDLE_BYTE = 0xfe;
/** The bytes of the sound object that hold the knob values. */
const SOUND_BYTES = 0x400;
const FLICK = 32;
const TAIL_MS = 1000;
const STRIKE_MS = 250;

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
  #value: { at: number; lo: number; hi: number } | undefined;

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
    await bench.#mode('free');
    await bench.run(4000);
    await bench.press({ key: 'NO' });
    await bench.run(800);
    return bench;
  }

  get session() {
    return this.#emulator.session;
  }

  /** The session as the flows of the device tests take it. */
  runtime() {
    const { session } = this;
    return withWaitApi({ session, dk: emulatorDk(session), close: async () => {} });
  }

  /** Whether the value of the chosen knob can be read back. */
  get readable(): boolean {
    return this.#value !== undefined;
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

  async #turn(encoder: Knob['encoder'], detents: number, events: number): Promise<void> {
    for (let i = 0; i < events; i++) {
      await this.session.turn(`ENC ${encoder}`, detents);
      await this.run(12);
    }
    await this.run(300);
  }

  async #soundValues(): Promise<Map<number, number>> {
    const sound = await soundObjectAddress(this.runtime(), this.#device, 1);
    const from = (sound & ~3) >>> 0;
    const { values } = await this.session.client.call<{ values: number[] }>('mem.cf.peek', {
      addr: from,
      words: SOUND_BYTES / 4,
    });
    return new Map(
      values.flatMap((v, i) => [[from + 4 * i, v >>> 16] as const, [from + 4 * i + 2, v & 0xffff] as const]),
    );
  }

  async #read(at: number): Promise<number> {
    const value = (await this.session.client.memPeek((at & ~3) >>> 0))!;
    return (value >>> (at & 2 ? 0 : 16)) & 0xffff;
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
    const before = await this.#soundValues();
    await this.#turn(knob.encoder, 8, 3);
    const up = await this.#soundValues();
    await this.#turn(knob.encoder, -8, 6);
    const down = await this.#soundValues();
    // rose with the first turn and fell with the second
    const found = [...up].find(([at, value]) => value > before.get(at)! && value > down.get(at)!);
    this.#value = undefined;
    if (found) {
      await this.#turn(knob.encoder, FLICK, 20);
      const hi = await this.#read(found[0]);
      await this.#turn(knob.encoder, -FLICK, 20);
      const lo = await this.#read(found[0]);
      if (hi > lo) this.#value = { at: found[0], lo, hi };
    }
    await this.rewind(knob);
  }

  /** The knob to the start of the course. */
  async rewind(knob: Knob): Promise<void> {
    await this.#turn(knob.encoder, -FLICK, 20);
  }

  /** Whether the control change moves the value of the chosen knob. */
  async follows(knob: Knob): Promise<boolean> {
    if (knob.cc === undefined || !this.#value) return false;
    await this.control(knob.cc, 100);
    const high = await this.#read(this.#value.at);
    await this.control(knob.cc, 20);
    const low = await this.#read(this.#value.at);
    await this.control(knob.cc, 0);
    return high > low;
  }

  /** One take: the note sounds, the knob moves on the course (or rests), and the master output is captured. */
  async take(knob: Knob, how: How, course: Course, wav: string, wraps: number[] = []): Promise<Recorded> {
    const { client } = this.session;
    await this.run(TAIL_MS);
    await this.#mode('paused');
    const ms = (course.blocks * 2) / 3;
    const strikes = knob.struck ? Math.ceil(ms / STRIKE_MS) : 1;
    const trig = this.session.key('TRIG 1');
    const events: { at_instr: number; button?: number; down?: boolean; turn?: number; detents?: number }[] = [];
    for (let i = 0; i < strikes; i++) {
      const at = 1 + i * STRIKE_MS;
      const release = knob.struck ? at + STRIKE_MS - 50 : ms + 20;
      events.push({ at_instr: at * PER_MS, button: trig, down: true });
      events.push({ at_instr: Math.round(release * PER_MS), button: trig, down: false });
    }
    if (how === 'knob')
      for (const turn of course.turns)
        events.push({ at_instr: Math.round((1 + turn.ms) * PER_MS), turn: code(knob.encoder), detents: turn.detents });
    events.sort((a, b) => a.at_instr - b.at_instr);
    await client.call('pcm.tap', { action: 'capture', path: wav });
    let samples: { values: (number | null)[] }[];
    try {
      await client.call('input.schedule', { events, from_now: true });
      if (how === 'midi')
        await client.call('midi.in', {
          bytes: course.midi.flatMap((v) => (v === null ? [IDLE_BYTE, IDLE_BYTE, IDLE_BYTE] : [0xb0, knob.cc!, v])),
          period: BYTE,
        });
      const at = this.#value ? (this.#value.at & ~3) >>> 0 : 0x4000_0000;
      samples = (await client.memSample([at], BLOCK, course.blocks)).samples;
    } finally {
      await client.call('pcm.tap', { action: 'capture_stop' });
    }
    // the last release
    await client.memSample([0x4000_0000], 60 * PER_MS, 2);
    await this.#mode('free');
    const value = this.#value;
    const positions = value
      ? samples.map((s) => {
          const word = (s.values[0]! >>> (value.at & 2 ? 0 : 16)) & 0xffff;
          return Math.min(1, Math.max(0, (word - value.lo) / (value.hi - value.lo)));
        })
      : [];
    return {
      wav: path.basename(wav),
      positions,
      triggers: [...Array.from({ length: strikes }, (_, i) => 1 + i * STRIKE_MS), ...(knob.struck ? [] : wraps)].map(
        (at) => Math.floor((at * PER_MS) / BLOCK),
      ),
    };
  }
}
