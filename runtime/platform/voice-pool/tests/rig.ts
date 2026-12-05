import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect } from 'vitest';
import type { DkSession } from '@digi/dk-session';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { repoRoot } from '@digi/test-support';
import type { CardRig } from '@digi/regression/runtime/card-rig.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { dspBytes } from '@digi/regression/runtime/dsp-state.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import type { TestRuntime } from '@digi/regression/support.ts';

/** The shared steps of the core/voice-pool device tests: two sines in stock slots 1 and 2 (test/stock-pool), the pool's state, the PCM tap. */

export const RATE = 48000;
export const HZ = { t1: 440, t2: 300 };
export const C4 = 60; // a sample plays at its own pitch on note 60
const DSP_FRAME = 0x2558dc; // the DSP's copy of the block frame

export function sine(seconds: number, hz: number): Uint8Array {
  const frames = Math.round(seconds * RATE);
  const pcm = Buffer.alloc(frames * 2);
  for (let n = 0; n < frames; n++) pcm.writeInt16LE(Math.round(6000 * Math.sin((2 * Math.PI * hz * n) / RATE)), n * 2);
  const h = Buffer.alloc(44);
  h.write('RIFF', 0);
  h.writeUInt32LE(36 + pcm.length, 4);
  h.write('WAVEfmt ', 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * 2, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36);
  h.writeUInt32LE(pcm.length, 40);
  return Uint8Array.from(Buffer.concat([h, pcm]));
}

const be32 = (v: number) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(v >>> 0);
  return b;
};

/** test/stock-pool: load a card file into stock slot `slot` on the sample loader worker (RAM only). */
async function loadSlot(dk: DkSession, rt: TestRuntime, slot: number, file: string): Promise<number> {
  const body = Buffer.concat([Buffer.from([1]), be32(slot), Buffer.from([0]), Buffer.from(`${file}\0`)]);
  expect((await dk.request(0x38, body)).status, 'stock-pool load').toBe(0);
  for (let i = 0; i < 300; i++) {
    const b = Buffer.from((await dk.request(0x39, Buffer.alloc(0))).body);
    if (b.readUInt32BE(0) === 2) return b.readInt32BE(8) === 0 ? b.readInt32BE(4) : -1000 + b.readInt32BE(8);
    await rt.ui.wait({ ms: 50, why: 'the sample loader worker' });
  }
  return -2000;
}

export async function u32(rt: Rt, addr: number): Promise<number> {
  return (await rt.session.client.memPeek(addr >>> 0))! >>> 0;
}
export async function bytes(rt: Rt, addr: number, n: number): Promise<number[]> {
  const out: number[] = [];
  for (let i = 0; i < n; i += 4) {
    const w = await u32(rt, addr + i);
    out.push(w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff);
  }
  return out.slice(0, n);
}
export async function poke(rt: Rt, addr: number, data: number[]): Promise<void> {
  await rt.session.client.call('mem.cf.write', { addr: addr >>> 0, hex: Buffer.from(data).toString('hex') });
}

/** The words of slot k in the DSP's copy of the frame (DM 0x2558dc, the frame of the block before, each halfword little endian; finding 06). */
export async function slotWords(rt: Rt, k: number) {
  const b = await dspBytes(rt.session, DSP_FRAME, 0x13c + 0x60 * 16);
  const h = (off: number) => b.readUInt16LE(off);
  return { pitch: h(0x02 + 2 * k), vel: h(0x34 + 2 * k), type: h(0x94 + 2 * k), sample: h(0xda + 0x60 * k + 6) };
}

export interface Pool {
  owner: number[];
  gate: number[];
  pair: number[];
  log: { block: number; track: number; slot: number; note: number; how: number }[];
}

export function readWav(file: string): Float32Array {
  const w = readFileSync(file);
  const n = Math.floor((w.length - 44) / 8);
  const l = new Float32Array(n);
  for (let i = 0; i < n; i++) l[i] = w.readFloatLE(44 + i * 8);
  return l;
}
/** Amplitude of the sine of `hz` in x over [from, to) (Goertzel). */
export function tone(x: Float32Array, hz: number, from: number, to: number): number {
  const w = (2 * Math.PI * hz) / RATE;
  let re = 0;
  let im = 0;
  const end = Math.min(to, x.length);
  for (let i = Math.max(0, from); i < end; i++) {
    re += x[i]! * Math.cos(w * i);
    im -= x[i]! * Math.sin(w * i);
  }
  return (2 * Math.hypot(re, im)) / Math.max(1, end - from);
}
export const hzOf = (base: number, note: number) => base * 2 ** ((note - C4) / 12);

/** The helpers that need the test file's rig. */
/** VOICES DYN in the module's byte (`vp_voices`): the track plays on the voices no track reserves. */
export const DYN = 0xff;
const reserved = (v: number) => (v === DYN ? 0 : v > 1 ? v : 1);
/**
 * The 16 VOICES bytes after giving `track` the value `n` (DYN or 1..16 reserved), from `cur`: when the reservations pass 16, tracks 16, 15, ... that
 * reserve 1 go to DYN (the menu would ask the user to do that first). A track set back to 1 with no other track above 1 gives every track 1 again
 * (the stock frame).
 */
export function voicesLayout(cur: number[], track: number, n: number): number[] {
  const v = [...cur];
  v[track] = n;
  if (n === 1 && v.every((x) => reserved(x) <= 1)) return Array(16).fill(1);
  const sum = () => v.reduce((a, x) => a + reserved(x), 0);
  for (let t = 15; t >= 0 && sum() > 16; t--) if (t !== track && reserved(v[t]!) === 1) v[t] = DYN;
  return v;
}

export function voiceRig(kit: CardRig) {
  const sym = (n: string) => planSymbol(kit.plan, n);
  async function pool(rt: Rt): Promise<Pool> {
    const n = await u32(rt, sym('vp_log_n'));
    const raw = await bytes(rt, sym('vp_log'), 32 * 8);
    const log = [];
    for (let i = Math.max(0, n - 32); i < n; i++) {
      const o = (i % 32) * 8;
      log.push({
        block: ((raw[o]! << 24) | (raw[o + 1]! << 16) | (raw[o + 2]! << 8) | raw[o + 3]!) >>> 0,
        track: raw[o + 4]!,
        slot: raw[o + 5]!,
        note: raw[o + 6]!,
        how: raw[o + 7]!,
      });
    }
    return {
      owner: await bytes(rt, sym('vp_owner'), 16),
      gate: await bytes(rt, sym('vp_gate'), 16),
      pair: await bytes(rt, sym('vp_pair'), 16),
      log,
    };
  }
  async function stats(rt: Rt): Promise<number[]> {
    const s = sym('vp_stats');
    return [await u32(rt, s), await u32(rt, s + 4), await u32(rt, s + 8), await u32(rt, s + 12)];
  }
  async function setPara(rt: Rt, track: number, mode: number) {
    await poke(rt, sym('vp_para') + track, [mode]);
  }
  /** VOICES of `track` (DYN or 1..16 reserved), other tracks to DYN as needed (`voicesLayout`); all 16 bytes in one write. */
  async function setVoices(rt: Rt, track: number, n: number) {
    await poke(rt, sym('vp_voices'), voicesLayout(await bytes(rt, sym('vp_voices'), 16), track, n));
  }
  /** All 16 VOICES bytes at once. */
  async function setPool(rt: Rt, v: number[]) {
    await poke(rt, sym('vp_voices'), v);
  }
  /** Run `play` with the main output captured to `name`.wav; the capture as samples. */
  async function capture(rt: Rt, name: string, play: () => Promise<void>): Promise<Float32Array> {
    const file = path.join(kit.artifacts, `${name}.wav`);
    await rpc(rt.session, 'pcm.tap', { action: 'capture', path: file });
    try {
      await play();
    } finally {
      await rpc(rt.session, 'pcm.tap', { action: 'capture_stop' });
    }
    await rt.ui.wait({ ms: 50, why: 'the last samples reach the capture' });
    return readWav(file);
  }
  async function notes(rt: Rt, ch: number, list: number[], on: boolean, gapMs = 4) {
    for (const n of list) {
      if (on) await sendNote(rt, ch, n, 100);
      else await sendNoteOff(rt, ch, n);
      await rt.ui.wait({ ms: gapMs, why: 'the next MIDI note in another block' });
    }
  }
  /** A boot with test/stock-pool and the two sines in stock slots 1 (track 1) and 2 (track 2). */
  async function loadSines(tag: string): Promise<TestRuntime & Rt> {
    const spec = { modules: ['test/stock-pool'], selection: [kit.mod('test/stock-pool').name] };
    const rt = (await kit.load(tag, spec)) as TestRuntime & Rt;
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const loaded = await kit.usb(rt, async (dk) => {
      const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
      await backend.mkdir('vp');
      const out: number[] = [];
      for (const [slot, name, hz] of [[1, 'a', HZ.t1], [2, 'b', HZ.t2]] as const) {
        const prepared = prepareUpload(sample, `${name}.wav`, sine(4, hz));
        await backend.put('vp', prepared);
        out.push(await loadSlot(dk, rt, slot, `/vp/${name}`));
      }
      return out;
    });
    expect(loaded, 'both sines are in stock slots 1 and 2').toEqual([0, 0]);
    expect((await slotWords(rt, 0)).sample, 'track 1 plays slot 1').toBe(1);
    expect((await slotWords(rt, 1)).sample, 'track 2 plays slot 2').toBe(2);
    return rt;
  }
  return { sym, pool, stats, setPara, setVoices, setPool, capture, notes, loadSines };
}
