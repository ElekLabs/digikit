import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, test } from 'vitest';
import type { DkSession } from '@digi/dk-session';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, repoRoot } from '@digi/test-support';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { encodeSettings } from '@digi/regression/runtime/project-kit.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { sendCc, sendMidi, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { dspBytes } from '@digi/regression/runtime/dsp-state.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import type { TestRuntime } from '@digi/regression/support.ts';
import { DYN, voicesLayout } from './rig.ts';

/**
 * core/voice-pool (cf.voice.hook.note_on, note_off, frame_end): the 16 DSP voices as one pool. Device test because only the firmware shows it: the block
 * interrupt builds the frame the DSP plays, and the audio comes from the stock sample voices. Track 1 plays a 440 Hz sine (stock slot 1), track 2 a
 * 300 Hz sine (slot 2), loaded into the stock pool by test/stock-pool; notes come in over USB MIDI (channel n = track n). The frame's slot words, the pool's
 * state (vp_owner, vp_gate, vp_log) and the main output (Goertzel tones, sample steps) are read.
 */

const ROOTS = rootsOf('voice-pool');
const DSP_FRAME = 0x2558dc; // the DSP's copy of the block frame
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler (finding 125; what core/health reads)
const RATE = 48000;
const BLOCK_BUDGET = 1e9 / 1500; // dsp_clock_hz / blocks per second (devices/digitakt-ii.toml)
const HZ = { t1: 440, t2: 300 };
const C4 = 60; // a sample plays at its own pitch on note 60

const kit = cardRig('dt2', 'voice-pool', {
  devices: ['dt2'],
  dsp: 'sharc',
  roots: ROOTS,
  project: true,
  uploads: true,
  relaxFs: true,
  initial: () => ({ selection: [] }),
  storeExtra: [cardStore('dt2').setB],
});

function sine(seconds: number, hz: number): Uint8Array {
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

async function u32(rt: Rt, addr: number): Promise<number> {
  return (await rt.session.client.memPeek(addr >>> 0))! >>> 0;
}
async function bytes(rt: Rt, addr: number, n: number): Promise<number[]> {
  const out: number[] = [];
  for (let i = 0; i < n; i += 4) {
    const w = await u32(rt, addr + i);
    out.push(w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff);
  }
  return out.slice(0, n);
}

/** The words of slot k in the DSP's copy of the frame (DM 0x2558dc, the frame of the block before, the ColdFire frame with each halfword little endian; finding 06): its pitch (note << 8), velocity,
 * machine type and the sample slot of its sound block. This is the frame the DSP played: the ColdFire's own frame is rebuilt from the stock state at
 * every block before the pool's hook moves the slots, so a peek there can land between the two. */
async function slotWords(rt: Rt, k: number) {
  const b = await dspBytes(rt.session, DSP_FRAME, 0x13c + 0x60 * 16);
  const h = (off: number) => b.readUInt16LE(off); // the DSP stores each frame halfword little endian
  return { pitch: h(0x02 + 2 * k), vel: h(0x34 + 2 * k), type: h(0x94 + 2 * k), sample: h(0xda + 0x60 * k + 6) };
}

/** The words of the slots `ks`, read until `ok` holds (at most 10 reads, 2 emulated ms apart: the DSP's copy follows the frame a block later). */
async function settledWords(rt: Rt, ks: number[], ok: (w: Awaited<ReturnType<typeof slotWords>>[]) => boolean) {
  let w = await Promise.all(ks.map((k) => slotWords(rt, k)));
  for (let i = 0; i < 10 && !ok(w); i++) {
    await rt.ui.wait({ ms: 2, why: 'the next block' });
    w = await Promise.all(ks.map((k) => slotWords(rt, k)));
  }
  return w;
}

interface Pool {
  owner: number[];
  gate: number[];
  pair: number[];
  log: { block: number; track: number; slot: number; note: number; how: number }[];
}
async function pool(rt: Rt): Promise<Pool> {
  const sym = (n: string) => planSymbol(kit.plan, n);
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
  const s = planSymbol(kit.plan, 'vp_stats');
  return [await u32(rt, s), await u32(rt, s + 4), await u32(rt, s + 8), await u32(rt, s + 12)];
}

async function setPara(rt: Rt, track: number, mode: number) {
  await rt.session.client.call('mem.cf.write', { addr: planSymbol(kit.plan, 'vp_para') + track, hex: mode.toString(16).padStart(2, '0') });
}
const PARA = { off: 0, time: 1, timeRtrg: 2, dist: 3, distRtrg: 4 } as const;
const VOICE_REC = 0x2412cc; // the DSP's voice records, 0x1d8 bytes each; +0x1b0 the 64-bit position
/** The high word of the stock position of voice v (the sample frame it plays, counting up in forward play). */
async function position(rt: Rt, v: number): Promise<number> {
  return (await dspBytes(rt.session, VOICE_REC + 0x1d8 * v + 0x1b4, 4)).readInt32LE(0);
}

/** VOICES of `track` (DYN or 1..16 reserved), other tracks to DYN as needed (rig.ts `voicesLayout`); all 16 bytes in one write. */
async function setVoices(rt: Rt, track: number, n: number) {
  const addr = planSymbol(kit.plan, 'vp_voices');
  await setPool(rt, voicesLayout(await bytes(rt, addr, 16), track, n));
}
async function setPool(rt: Rt, v: number[]) {
  await rt.session.client.call('mem.cf.write', { addr: planSymbol(kit.plan, 'vp_voices'), hex: Buffer.from(v).toString('hex') });
}

function readWav(file: string): Float32Array {
  const w = readFileSync(file);
  const n = Math.floor((w.length - 44) / 8);
  const l = new Float32Array(n);
  for (let i = 0; i < n; i++) l[i] = w.readFloatLE(44 + i * 8);
  return l;
}
/** Amplitude of the sine of `hz` in x over [from, to) (Goertzel). */
function tone(x: Float32Array, hz: number, from: number, to: number): number {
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
const hzOf = (base: number, note: number) => base * 2 ** ((note - C4) / 12);
/** The largest step between two samples in [from, to). */
function maxStep(x: Float32Array, from: number, to: number): number {
  let m = 0;
  for (let i = Math.max(1, from); i < Math.min(to, x.length); i++) m = Math.max(m, Math.abs(x[i]! - x[i - 1]!));
  return m;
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

/** The DSP's cycles per block, averaged over `n` reads 5 emulated ms apart. */
async function dspCycles(rt: Rt, n = 40): Promise<number> {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const w = await u32(rt, REC);
    sum += w;
    await rt.ui.wait({ ms: 5, why: 'the next DSP blocks' });
  }
  return sum / n;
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

test(
  'DT2 1.17 voice pool: stock mono at VOICES 1, chords, stealing order, the borrowed track plays, no stuck notes, faded steals, DSP cost',
  async () => {
    const rt = await loadSines('pool');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const report: Record<string, unknown> = {};
    const idle = await dspCycles(rt);

    // 1. VOICES 1 (the default): stock mono, the last of three held notes sounds, no slot moves.
    const chord = [60, 64, 67];
    const mono = await capture(rt, 'mono', async () => {
      await notes(rt, 1, chord, true);
      await rt.ui.wait({ ms: 300, why: 'the chord sounds' });
    });
    const p1 = await pool(rt);
    const monoTones = chord.map((n) => tone(mono, hzOf(HZ.t1, n), mono.length - 9600, mono.length));
    report.mono = { tones: monoTones, owner: p1.owner };
    expect(p1.owner, 'VOICES 1: every track in its own slot').toEqual([...Array(16).keys()]);
    expect(monoTones[2], 'VOICES 1: the last note sounds').toBeGreaterThan(0.005);
    expect(monoTones[0]! + monoTones[1]!, 'VOICES 1: the earlier notes are cut (mono)').toBeLessThan(monoTones[2]! * 0.1);
    await notes(rt, 1, chord, false);
    await rt.ui.wait({ ms: 400, why: 'the release' });

    // 2. VOICES 4 on track 1: the three held notes are a chord on three slots, each with its own pitch and track 1's sample.
    await setVoices(rt, 0, 4);
    const poly = await capture(rt, 'chord', async () => {
      await notes(rt, 1, chord, true);
      await rt.ui.wait({ ms: 300, why: 'the chord sounds' });
    });
    const p2 = await pool(rt);
    const chordSlots = p2.log.slice(-3).map((l) => l.slot);
    const want = chord.map((n) => n << 8);
    const words = await settledWords(rt, chordSlots, (w) => w.every((x, i) => x.pitch === want[i] && x.sample === 1));
    const polyTones = chord.map((n) => tone(poly, hzOf(HZ.t1, n), poly.length - 9600, poly.length));
    report.chord = { slots: chordSlots, words, tones: polyTones, log: p2.log.slice(-3) };
    expect(new Set(chordSlots).size, 'three notes on three slots').toBe(3);
    expect(words.map((w) => w.pitch), 'each slot has its note').toEqual(chord.map((n) => n << 8));
    expect(words.map((w) => w.sample), "each slot plays track 1's sample").toEqual([1, 1, 1]);
    for (const [i, t] of polyTones.entries()) expect(t, `chord note ${chord[i]} sounds`).toBeGreaterThan(0.005);
    await notes(rt, 1, chord, false);
    await rt.ui.wait({ ms: 400, why: 'the release' });
    expect((await pool(rt)).gate, 'no gate held after the note-offs').toEqual(Array(16).fill(0));

    // 2b. Live keys: KEYBOARD mode on track 1, three trig keys held together are three notes on three slots; letting go releases them.
    const startN = (await pool(rt)).log.length;
    const logN = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    await rt.ui.tap('KEYBOARD', { until: { ms: 200, why: 'the keyboard view' } });
    const keys = ['TRIG 9', 'TRIG 11', 'TRIG 13'];
    for (const k of keys) {
      await rt.session.client.inputButton(button(k), true);
      await rt.ui.wait({ ms: 20, why: 'the key is held' });
    }
    await rt.ui.wait({ ms: 200, why: 'the keys sound' });
    const pk = await pool(rt);
    const keyStarts = (await u32(rt, planSymbol(kit.plan, 'vp_log_n'))) - logN;
    const live = pk.log.slice(-3);
    for (const k of keys) await rt.session.client.inputButton(button(k), false);
    await rt.ui.wait({ ms: 400, why: 'the release' });
    await rt.ui.tap('KEYBOARD', { until: { ms: 200, why: 'back to the step view' } });
    report.keys = { live, keyStarts, startN };
    expect(keyStarts, 'three held keys start three notes').toBe(3);
    expect(new Set(live.map((l) => l.slot)).size, 'on three slots').toBe(3);
    expect(new Set(live.map((l) => l.note)).size, 'with three pitches').toBe(3);
    expect((await pool(rt)).gate, 'no gate held after the keys are let go').toEqual(Array(16).fill(0));

    // 3. Every track DYN (the shared pool): 16 held notes of track 1 take every slot; track 2's note then steals the oldest (faded), track 1's next
    // note its own next oldest.
    await setPool(rt, Array(16).fill(DYN));
    const held = [...Array(16).keys()].map((i) => 48 + i);
    await notes(rt, 1, held, true);
    await rt.ui.wait({ ms: 200, why: 'the 16 notes sound' });
    const full = await pool(rt);
    const busy = await dspCycles(rt);
    expect(full.gate, 'all 16 slots held').toEqual(Array(16).fill(1));
    expect(full.owner, 'all 16 slots are track 1').toEqual(Array(16).fill(0));
    const order = full.log.slice(-16).map((l) => l.slot);
    const before = await stats(rt);
    const steal = await capture(rt, 'steal', async () => {
      await rt.ui.wait({ ms: 100, why: 'steady state' });
      await sendNote(rt, 2, 60, 100);
      await rt.ui.wait({ ms: 200, why: "track 2's note" });
    });
    const p3 = await pool(rt);
    const t2 = p3.log.at(-1)!;
    const after = await stats(rt);
    const t2Words = (await settledWords(rt, [t2.slot], (w) => w[0]!.sample === 2))[0]!;
    // the steal lands about 100 ms into the capture; compare the largest sample step around it with the steady state before it
    const at = Math.round(0.1 * RATE);
    const steady = maxStep(steal, 0, at - 480);
    const around = maxStep(steal, at - 480, at + 4800);
    const t2Tone = tone(steal, HZ.t2, steal.length - 4800, steal.length);
    report.steal = { order, t2, t2Words, steady, around, t2Tone, stats: [before, after] };
    expect(t2.track, "track 2's note starts").toBe(1);
    expect(t2.slot, "track 2 takes the slot of track 1's oldest note").toBe(order[0]);
    expect(t2.how, 'after a fade').toBe(2);
    expect(t2Words.sample, "the slot now plays track 2's sample").toBe(2);
    expect(t2Tone, "track 2's tone sounds").toBeGreaterThan(0.003);
    expect(around, 'no click: the steal steps no more than the steady chord').toBeLessThan(steady * 1.5 + 0.002);
    await sendNote(rt, 1, 70, 100);
    await rt.ui.wait({ ms: 50, why: "track 1's 17th note" });
    const p4 = await pool(rt);
    report.steal2 = p4.log.at(-1);
    expect(p4.log.at(-1)!.slot, "track 1's next note takes the next oldest").toBe(order[1]);

    // 4. No stuck notes: every note-off releases its slot.
    await sendNoteOff(rt, 2, 60);
    await notes(rt, 1, [...held, 70], false);
    await rt.ui.wait({ ms: 500, why: 'the releases' });
    const end = await pool(rt);
    expect(end.gate, 'no gate held after the note-offs').toEqual(Array(16).fill(0));
    // 4b. Release first (Nina style): 16 held notes fill the pool; three of them are let go and still sound in their release; the next notes take the
    // releasing slots (the oldest note first), the 13 held notes are untouched.
    const pad = [...Array(16).keys()].map((i) => 72 + i);
    await notes(rt, 1, pad, true);
    await rt.ui.wait({ ms: 100, why: 'the 16 notes sound' });
    const padLog = (await pool(rt)).log.slice(-16);
    const slotOf = new Map(padLog.map((l) => [l.note, l.slot]));
    const letGo = [pad[8]!, pad[3]!, pad[5]!];
    await notes(rt, 1, letGo, false);
    await rt.ui.wait({ ms: 50, why: 'the three releases start' });
    const heldSlots = pad.filter((n) => !letGo.includes(n)).map((n) => slotOf.get(n)!);
    await sendNote(rt, 1, 95, 100);
    await rt.ui.wait({ ms: 30, why: 'the new note' });
    await sendNote(rt, 1, 96, 100);
    await rt.ui.wait({ ms: 30, why: 'the second new note' });
    const pr = await pool(rt);
    const took = pr.log.slice(-2);
    report.releaseFirst = { padSlots: [...slotOf.entries()], took, gate: pr.gate };
    expect(new Set(padLog.map((l) => l.slot)).size, '16 notes on 16 slots').toBe(16);
    expect(took.map((l) => l.slot), 'the new notes take the releasing slots, the oldest note first').toEqual([slotOf.get(pad[3]!), slotOf.get(pad[5]!)]);
    expect(took.map((l) => l.how), 'no held note is cut').toEqual([0, 0]);
    expect(heldSlots.map((k) => pr.gate[k]), 'the 13 held notes still hold their slots').toEqual(Array(13).fill(1));
    expect(heldSlots.map((k) => pr.owner[k]), 'and stay track 1').toEqual(Array(13).fill(0));
    await notes(rt, 1, [...pad, 95, 96], false);
    await rt.ui.wait({ ms: 300, why: 'the releases' });
    expect((await pool(rt)).gate, 'no gate held after the note-offs').toEqual(Array(16).fill(0));

    const silent = await capture(rt, 'silent', async () => {
      await rt.ui.wait({ ms: 1500, why: 'the release tails end' });
    });
    const env = [];
    for (let i = 0; i + 4800 <= silent.length; i += 4800) env.push(+tone(silent, HZ.t1, i, i + 4800).toFixed(5));
    report.silent = env;
    console.log(`VP silent ${JSON.stringify(env)} gates ${JSON.stringify(end.gate)} owner ${JSON.stringify(end.owner)}`);
    expect(tone(silent, HZ.t1, silent.length - 4800, silent.length), 'nothing sounds on').toBeLessThan(0.001);

    // R1. Reserved voices: track 1 reserves 4, track 2 reserves 2, tracks 3..12 one each, 13..16 DYN (16 in all: no unreserved voice). Track 1 plays
    // on its four slots only (its home slot, then the next ones no reserving track's home is), track 2 keeps its two under six notes of track 1.
    await setPool(rt, [4, 2, ...Array(10).fill(1), DYN, DYN, DYN, DYN]);
    await rt.ui.wait({ ms: 5, why: 'the next block works out the reservations' });
    const resRaw = await bytes(rt, planSymbol(kit.plan, 'vp_res'), 34);
    const res = [...Array(17).keys()].map((i) => (resRaw[2 * i]! << 8) | resRaw[2 * i + 1]!);
    const slotsOf = (m: number) => [...Array(16).keys()].filter((k) => (m >> k) & 1);
    report.reserve = { res: res.map((m) => slotsOf(m)) };
    expect(slotsOf(res[0]!), 'track 1: home, then the next free slots after it').toEqual([0, 12, 13, 14]);
    expect(slotsOf(res[1]!), 'track 2: home, then the next one left').toEqual([1, 15]);
    expect(res[16], 'no unreserved slot').toBe(0);
    await notes(rt, 2, [60, 67], true, 20);
    const six = [48, 50, 52, 53, 55, 57];
    await notes(rt, 1, six, true, 20);
    await rt.ui.wait({ ms: 100, why: 'the notes sound' });
    const pr1 = await pool(rt);
    const t1Starts = pr1.log.slice(-6);
    report.reserve = { ...(report.reserve as object), t1Starts, owner: pr1.owner, gate: pr1.gate };
    expect(t1Starts.every((l) => l.track === 0 && [0, 12, 13, 14].includes(l.slot)), 'track 1 plays on its four slots only').toBe(true);
    expect(t1Starts.slice(4).map((l) => l.how), 'its fifth and sixth notes take its own oldest').toEqual([1, 1]);
    expect([pr1.owner[1], pr1.owner[15], pr1.gate[1], pr1.gate[15]], "track 2's two notes keep their voices").toEqual([1, 1, 1, 1]);
    await notes(rt, 1, six, false);
    await notes(rt, 2, [60, 67], false);
    await rt.ui.wait({ ms: 300, why: 'the releases' });
    expect((await pool(rt)).gate, 'no gate held after the note-offs').toEqual(Array(16).fill(0));

    // R2. A DYN track with no unreserved voice plays nothing new: track 2 DYN, track 1 reserves 4, tracks 3..14 one each (16 in all). Its note
    // is dropped (counted), takes no reserved voice and does not sound; nothing faults.
    await setPool(rt, [4, DYN, ...Array(12).fill(1), DYN, DYN]);
    await notes(rt, 1, [60, 64, 67], true, 20);
    await rt.ui.wait({ ms: 100, why: "track 1's chord" });
    const sR2 = await stats(rt);
    const nR2 = (await pool(rt)).log.length;
    const lostCap = await capture(rt, 'dyn-none', async () => {
      await sendNote(rt, 2, 60, 100);
      await rt.ui.wait({ ms: 200, why: "track 2's note" });
    });
    const pr2 = await pool(rt);
    const sR2b = await stats(rt);
    report.dynNone = { dropped: sR2b[3]! - sR2[3]!, newStarts: pr2.log.length - nR2, owner: pr2.owner, gate: pr2.gate };
    expect(sR2b[3]! - sR2[3]!, "track 2's note is dropped").toBe(1);
    expect(pr2.log.length - nR2, 'no note starts').toBe(0);
    expect(pr2.owner.filter((o) => o === 1).length, 'no slot is track 2').toBe(0);
    expect(tone(lostCap, HZ.t2, lostCap.length - 4800, lostCap.length), "track 2's tone does not sound").toBeLessThan(0.001);
    expect(tone(lostCap, hzOf(HZ.t1, 64), lostCap.length - 4800, lostCap.length), "track 1's chord plays on").toBeGreaterThan(0.003);
    await sendNoteOff(rt, 2, 60);
    await notes(rt, 1, [60, 64, 67], false);
    await rt.ui.wait({ ms: 300, why: 'the releases' });

    // R3. A change while notes sound: every track DYN, track 1 holds eight notes; then track 2 reserves 8 (slots 1..8) and plays eight notes. They
    // take its slots, the ones track 1's notes still hold after a fade (no click); every note-off of track 1 still releases its note (none hangs).
    await setPool(rt, Array(16).fill(DYN));
    const eight = [...Array(8).keys()].map((i) => 48 + 2 * i);
    await notes(rt, 1, eight, true, 20);
    await rt.ui.wait({ ms: 100, why: 'the eight notes sound' });
    const t1Slots = (await pool(rt)).log.slice(-8).map((l) => l.slot);
    await setPool(rt, [DYN, 8, ...Array(14).fill(DYN)]);
    const change = await capture(rt, 'reserve-change', async () => {
      await rt.ui.wait({ ms: 100, why: 'steady state' });
      await notes(rt, 2, eight, true, 20);
      await rt.ui.wait({ ms: 200, why: "track 2's notes" });
    });
    const pr3 = await pool(rt);
    const t2Starts = pr3.log.slice(-8);
    const at3 = Math.round(0.1 * RATE);
    const steady3 = maxStep(change, 0, at3 - 480);
    const around3 = maxStep(change, at3 - 480, at3 + 9600);
    report.change = { t1Slots, t2Starts, steady3, around3 };
    expect(t2Starts.every((l) => l.track === 1 && l.slot >= 1 && l.slot <= 8), 'track 2 plays on its reserved slots 1..8').toBe(true);
    expect(
      t2Starts.filter((l) => t1Slots.includes(l.slot)).every((l) => l.how === 2),
      "a slot track 1's note held is taken after a fade",
    ).toBe(true);
    expect(around3, 'no click').toBeLessThan(steady3 * 1.5 + 0.002);
    await notes(rt, 1, eight, false);
    await notes(rt, 2, eight, false);
    await rt.ui.wait({ ms: 500, why: 'the releases' });
    expect((await pool(rt)).gate, 'no note hangs after the change').toEqual(Array(16).fill(0));
    await setPool(rt, Array(16).fill(1));
    let back = await pool(rt);
    for (let i = 0; i < 40 && back.owner.some((o, k) => o !== k); i++) {
      await rt.ui.wait({ ms: 250, why: 'the release tails end: a slot goes back to its track once the DSP reports it silent' });
      back = await pool(rt);
    }
    expect(back.owner, 'VOICES 1 everywhere again: every track in its own slot').toEqual([...Array(16).keys()]);
    // 6. Chords from trigs: live recording on track 1 (VOICES 4) keeps a held MIDI chord as one trig with NOT2..NOT3 (the recorder's chord path), and
    // its playback starts the three notes in one block, on three slots.
    await setVoices(rt, 0, 4);
    await rt.ui.tap('PLAY', { until: { ms: 30, why: 'live recording starts' }, held: 'RECORD' });
    await rt.ui.wait({ ms: 300, why: 'into the pattern' });
    await notes(rt, 1, chord, true, 2);
    await rt.ui.wait({ ms: 200, why: 'the chord is held' });
    await notes(rt, 1, chord, false, 2);
    await rt.ui.wait({ ms: 2300, why: 'the pattern plays the recorded trig again' });
    await rt.ui.tap('STOP', { until: { ms: 100, why: 'stopped' } });
    await rt.ui.wait({ ms: 500, why: 'the release' });
    const rec = (await pool(rt)).log.filter((l) => l.track === 0).slice(-3);
    report.trigChord = rec;
    expect(rec.map((l) => l.note).sort(), 'the played-back trig holds the chord').toEqual([...chord].sort());
    expect(new Set(rec.map((l) => l.block)).size, 'the three notes start in one block').toBe(1);
    expect(new Set(rec.map((l) => l.slot)).size, 'on three slots').toBe(3);
    await rt.ui.tap('STOP', { until: { ms: 100, why: 'stopped' } });

    // 5. DSP cost: the DSP's cycles per block with 16 sample voices against none.
    report.dsp = { idle, busy, perVoice: (busy - idle) / 16, budget: BLOCK_BUDGET, headroom: BLOCK_BUDGET - busy };
    record(kit.artifacts, 'voice-pool', report);
    console.log(`VP ${JSON.stringify(report)}`);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('voice pool');
  },
  1_200_000,
);

test(
  'DT2 1.17 DIGIKIT > VOICES: the saved key voice/reserve gives the module its VOICES at the boot; the old voice/count loads its counts as DYN',
  async () => {
    const boot = async (tag: string, key: string, value: Buffer) => {
      const saved = encodeSettings(1, [[key, value]]);
      const sector = Buffer.concat([saved, Buffer.alloc(512 - (saved.length % 512 || 512))]);
      const rt = (await kit.load(tag, { selection: [], foreign: { [cardStore('dt2').setA]: sector } })) as TestRuntime & Rt;
      return { rt, got: await bytes(rt, planSymbol(kit.plan, 'vp_voices'), 16) };
    };
    // 8 + 4 + 1 + 1 + 1 + 1 = 16 reserved; 0 is DYN: the menu gives them in an order that fits (DYN and 1 first)
    const reserve = Buffer.from([8, 4, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
    const a = await boot('saved', 'voice/reserve', reserve);
    expect(a.got, 'the saved reservations are in the module after the boot (the boot builds the SETTINGS list)').toEqual(
      [...reserve].map((v) => (v === 0 ? DYN : v)),
    );
    await a.rt.session.expectNoFault('saved VOICES');
    const counts = Buffer.from([4, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 16]);
    const b = await boot('saved-old', 'voice/count', counts);
    expect(b.got, 'the old counts on the shared pool (2..16) load as DYN, 1 stays 1').toEqual([...counts].map((v) => (v > 1 ? DYN : 1)));
    await b.rt.session.expectNoFault('saved old VOICES');
  },
  900_000,
);

test(
  'DT2 1.17 PARA: 32 notes on 16 voices, pairing by time and by pitch, retrig or not, the voice open while either note is held, steals only past 32, DSP cost',
  async () => {
    const rt = await loadSines('para');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const report: Record<string, unknown> = {};
    const hz = (n: number) => hzOf(HZ.t1, n);

    // 1. VOICES 16, PARA TIME: 32 held notes take the 16 voices, then pair onto them; no steal; each note sounds at its pitch; no clipping.
    await setVoices(rt, 0, 16);
    await setPara(rt, 0, PARA.time);
    const before = await stats(rt);
    const idle = await dspCycles(rt);
    const many = [...Array(32).keys()].map((i) => 36 + i);
    const full = await capture(rt, 'para-32', async () => {
      await notes(rt, 1, many.slice(0, 16), true);
      await rt.ui.wait({ ms: 100, why: 'the 16 voices sound' });
      await notes(rt, 1, many.slice(16), true);
      await rt.ui.wait({ ms: 400, why: 'the 32 notes sound' });
    });
    const p32 = await pool(rt);
    const busy32 = await dspCycles(rt);
    const after32 = await stats(rt);
    const hows = p32.log.slice(-16).map((l) => l.how);
    const tones = many.map((n) => tone(full, hz(n), full.length - 9600, full.length));
    let peak = 0;
    for (let i = 0; i < full.length; i++) peak = Math.max(peak, Math.abs(full[i]!));
    report.full = { pair: p32.pair, gate: p32.gate, hows, tones, peak, steals: after32[1]! - before[1]!, idle, busy32 };
    expect(p32.gate, 'all 16 voices held').toEqual(Array(16).fill(1));
    expect(p32.pair, 'every voice carries a second note').toEqual(Array(16).fill(1));
    expect(hows, 'notes 17 to 32 pair (no retrig in TIME)').toEqual(Array(16).fill(3));
    expect(after32[1]! - before[1]!, 'no note was stolen').toBe(0);
    for (const [i, t] of tones.entries()) expect(t, `note ${many[i]} sounds at its pitch`).toBeGreaterThan(0.002);
    expect(peak, 'no clipping').toBeLessThan(1);

    // 2. The 33rd note steals (all 32 are in use).
    await sendNote(rt, 1, 90, 100);
    await rt.ui.wait({ ms: 50, why: 'the 33rd note' });
    const s33 = await stats(rt);
    const l33 = (await pool(rt)).log.at(-1)!;
    report.n33 = { l33, steals: s33[1]! - after32[1]! };
    expect(l33.how === 3 || l33.how === 4, 'the 33rd note does not pair').toBe(false);
    await notes(rt, 1, [...many, 90], false);
    await rt.ui.wait({ ms: 400, why: 'the releases' });
    expect((await pool(rt)).gate, 'no gate held after the note-offs').toEqual(Array(16).fill(0));

    // 3. Pairing choice with VOICES 2: TIME pairs with the voice whose note started last, DIST with the voice nearest in pitch.
    await setVoices(rt, 0, 2);
    const pairWith = async (mode: number) => {
      await setPara(rt, 0, mode);
      await notes(rt, 1, [60, 72], true, 20);
      const lead = (await pool(rt)).log.slice(-2);
      await sendNote(rt, 1, 61, 100);
      await rt.ui.wait({ ms: 30, why: 'the third note pairs' });
      const p = await pool(rt);
      await notes(rt, 1, [60, 72, 61], false);
      await rt.ui.wait({ ms: 300, why: 'the releases' });
      return { slot60: lead[0]!.slot, slot72: lead[1]!.slot, third: p.log.at(-1)! };
    };
    const byTime = await pairWith(PARA.time);
    const byDist = await pairWith(PARA.dist);
    report.choice = { byTime, byDist };
    expect(byTime.third.slot, 'TIME: onto the voice of the note that started last (72)').toBe(byTime.slot72);
    expect(byDist.third.slot, 'DIST: onto the voice nearest in pitch (60)').toBe(byDist.slot60);

    // 3b. A second note that was let go gives its place to a new note (its voice's first note is still held): no held note is stolen.
    await setPara(rt, 0, PARA.time);
    await notes(rt, 1, [60, 72], true, 20);
    await notes(rt, 1, [61, 62], true, 20);
    await sendNoteOff(rt, 1, 61);
    await rt.ui.wait({ ms: 30, why: 'the second note 61 let go' });
    const sBefore = await stats(rt);
    const lost = (await pool(rt)).log.slice(-2)[0]!;
    await sendNote(rt, 1, 63, 100);
    await rt.ui.wait({ ms: 30, why: 'the fifth note' });
    const fifth = (await pool(rt)).log.at(-1)!;
    report.replace = { lost, fifth, steals: (await stats(rt))[1]! - sBefore[1]! };
    expect(fifth.how, 'the new note pairs').toBe(3);
    expect(fifth.slot, 'onto the voice whose second note was let go').toBe(lost.slot);
    expect((await stats(rt))[1]! - sBefore[1]!, 'no held note was stolen').toBe(0);
    await notes(rt, 1, [60, 72, 62, 63], false);
    await rt.ui.wait({ ms: 300, why: 'the releases' });

    // 4. Retrig: RTRG starts the voice again (its sample from the start), TIME does not (the first note plays on).
    await setVoices(rt, 0, 1);
    const retrig = async (mode: number) => {
      await setPara(rt, 0, mode);
      await sendNote(rt, 1, 60, 100);
      await rt.ui.wait({ ms: 300, why: 'the first note plays a while' });
      const k = (await pool(rt)).log.at(-1)!.slot;
      const p0 = await position(rt, 2 * k);
      await sendNote(rt, 1, 67, 100);
      await rt.ui.wait({ ms: 30, why: 'the second note joins' });
      const p1 = await position(rt, 2 * k);
      const l = (await pool(rt)).log.at(-1)!;
      await notes(rt, 1, [60, 67], false);
      await rt.ui.wait({ ms: 300, why: 'the releases' });
      return { p0, p1, how: l.how };
    };
    const noRtrg = await retrig(PARA.time);
    const rtrg = await retrig(PARA.timeRtrg);
    report.retrig = { noRtrg, rtrg };
    expect(noRtrg.how, 'TIME: a second note without a retrig').toBe(3);
    expect(noRtrg.p1, 'TIME: the first note plays on').toBeGreaterThan(noRtrg.p0);
    expect(rtrg.how, 'TIME RTRG: a second note with a retrig').toBe(4);
    expect(rtrg.p1, 'TIME RTRG: the voice starts again').toBeLessThan(rtrg.p0);

    // 5. The voice stays open while either note is held (each has its own amp envelope), and no click when the second note joins and leaves: the first note let go, the voice holds while the second is held.
    await setPara(rt, 0, PARA.time);
    const merged = await capture(rt, 'para-merged', async () => {
      await sendNote(rt, 1, 60, 100);
      await rt.ui.wait({ ms: 200, why: 'the first note' });
      await sendNote(rt, 1, 67, 100);
      await rt.ui.wait({ ms: 200, why: 'both notes' });
      await sendNoteOff(rt, 1, 60);
      await rt.ui.wait({ ms: 200, why: 'the first note let go' });
    });
    const pm = await pool(rt);
    const k = pm.log.at(-1)!.slot;
    report.merged = { gate: pm.gate[k], pair: pm.pair[k] };
    expect(pm.gate[k], 'the voice is held by the second note').toBe(1);
    const third = Math.floor(merged.length / 3);
    const g67 = tone(merged, hz(67), merged.length - 4800, merged.length);
    expect(g67, 'the second note sounds on after the first is let go').toBeGreaterThan(0.002);
    const joinStep = maxStep(merged, third - 480, third + 2400);
    const steadyStep = maxStep(merged, third - 4800, third - 480);
    report.merged = { ...(report.merged as object), g67, joinStep, steadyStep };
    expect(joinStep, 'no click when the second note joins').toBeLessThan(steadyStep * 2 + 0.002);
    await sendNoteOff(rt, 1, 67);
    await rt.ui.wait({ ms: 100, why: 'the second note let go' });
    expect((await pool(rt)).gate[k], 'the voice releases when both are let go').toBe(0);
    // The slot's second-note words leave the frame with the voice's tail (VOICES 1: the frame is the stock one again, slice bounds included).
    let tail = 0;
    while ((await pool(rt)).pair[k] && tail++ < 100) await rt.ui.wait({ ms: 100, why: "the voice's release tail" });
    await rt.ui.wait({ ms: 10, why: 'the next frames' });
    const gap0 = await sound(rt, k, 0x14);
    report.gapAfter = { tail, gap0 };
    expect((await pool(rt)).pair[k], 'the second note ended with the tail').toBe(0);
    expect(gap0 >> 8, "no second-note words stay in the slot's slice bounds").not.toBe(0xd1);

    report.dsp = { idle, busy32, perPairedNote: (busy32 - idle) / 32, budget: BLOCK_BUDGET, headroom: BLOCK_BUDGET - busy32, share: busy32 / BLOCK_BUDGET };
    record(kit.artifacts, 'voice-pool-para', report);
    console.log(`VPPARA ${JSON.stringify(report)}`);
    expect(busy32, 'at least 10 % of the block budget is left with 32 notes').toBeLessThan(BLOCK_BUDGET * 0.9);
    await setPara(rt, 0, PARA.off);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('PARA');
  },
  1_200_000,
);

// ANALOG's design profiles (src/analog.c) at 36: FLTR FREQ, ENV, AMP VOL and OVERDRIVE in 1/256 knob steps, the pitch in 1/100 cent; the virtual
// voice sets of 4, 5, 6 and 8 voices. ANALOG a scales them by a * 7 / 254 (3.5 times at 127), truncated as the C division; the drift (45 before
// the scale) the same way.
const PROFILE = {
  cents: [0, 160, -230, 80, -110, 590, -340, -1000],
  cutoff: [0, 307, -230, 102, -410, 742, -154, -1075],
  env: [0, -205, 282, 77, -128, 563, -384, 717],
  level: [0, -102, 77, -51, 128, -256, 51, -461],
  drive: [0, 154, 358, 77, 256, 589, 26, 1024],
};
const SET6 = [0, 1, 2, 3, 4, 5];
const scaled = (x: number, a: number) => Math.trunc((x * a * 7) / 254);
const DRIFT127 = scaled(45, 127) + 1;
async function ctl(rt: Rt, sym: string, track: number, v: number) {
  await rt.session.client.call('mem.cf.write', { addr: planSymbol(kit.plan, sym) + track, hex: v.toString(16).padStart(2, '0') });
}
/** A halfword of slot k's sound block in the DSP's copy of the frame (little endian). */
async function sound(rt: Rt, k: number, off: number): Promise<number> {
  return (await dspBytes(rt.session, DSP_FRAME + 0xda + 0x60 * k + off, 2)).readUInt16LE(0);
}
async function fine(rt: Rt, k: number): Promise<number> {
  const w = await u32(rt, planSymbol(kit.plan, 'vp_fine') + ((2 * k) & ~3));
  const h = k & 1 ? w & 0xffff : w >>> 16;
  return (h << 16) >> 16;
}
async function vvOf(rt: Rt, k: number): Promise<number> {
  return (await bytes(rt, planSymbol(kit.plan, 'vp_vv'), 16))[k]!;
}
/** The 64-bit step of voice v (signed, as a float). */
async function step(rt: Rt, v: number): Promise<number> {
  const b = await dspBytes(rt.session, VOICE_REC + 0x1d8 * v + 0x1a8, 8);
  return b.readInt32LE(4) * 2 ** 32 + b.readUInt32LE(0);
}

test(
  'DT2 1.17 ANALOG: 0 is the stock frame, fixed offsets per virtual voice in round robin and backtrack, the drift, with the pool and PARA, fresh offsets per note in RANDOM',
  async () => {
    const rt = await loadSines('analog');
    const report: Record<string, unknown> = {};
    const settle = async (n: number) => {
      await sendNote(rt, 1, n, 100);
      await rt.ui.wait({ ms: 60, why: 'the note and the frame' });
    };
    // the stock words of track 1's slot, ANALOG never on
    await settle(60);
    const base = { freq: await sound(rt, 0, 0x22), env: await sound(rt, 0, 0x26), vol: await sound(rt, 0, 0x50), drive: await sound(rt, 0, 0x5c), magic: await sound(rt, 0, 0x14), step: await step(rt, 0) };
    await sendNoteOff(rt, 1, 60);
    await rt.ui.wait({ ms: 50, why: 'off' });

    // 1. ANALOG 127, 6 round-robin voices, VOICES 1: each note takes the next virtual voice and carries its profile; the order repeats exactly.
    await ctl(rt, 'vp_analog', 0, 127);
    const seen: { vv: number; freq: number; env: number; vol: number; drive: number; fine: number; magic: number }[] = [];
    for (let i = 0; i < 12; i++) {
      await settle(60);
      seen.push({ vv: await vvOf(rt, 0), freq: await sound(rt, 0, 0x22), env: await sound(rt, 0, 0x26), vol: await sound(rt, 0, 0x50), drive: await sound(rt, 0, 0x5c), fine: await fine(rt, 0), magic: (await sound(rt, 0, 0x14)) >> 8 });
      if (i === 5) {
        // the setter rebuilds the stock step every block before the render scales it: read until a read lands after the render
        let st = await step(rt, 0);
        for (let r = 0; r < 20 && st === base.step; r++) {
          await rt.ui.wait({ ms: 1, why: 'a read after the render' });
          st = await step(rt, 0);
        }
        report.step5 = { step: st, fine: await fine(rt, 0) };
      }
      await sendNoteOff(rt, 1, 60);
      await rt.ui.wait({ ms: 30, why: 'off' });
    }
    report.rr = { base, seen };
    const v0 = seen[0]!.vv;
    expect(
      seen.map((x) => x.vv),
      'round robin over 6 virtual voices (the counter runs from the first note of the boot)',
    ).toEqual(seen.map((_, i) => (v0 + i) % 6));
    // src/analog.c add(): never below 0, never onto the top step 127 from below
    const offset = (b: number, d: number) => Math.max(0, Math.min(b >= 0x7f00 ? 0x7f00 : 0x7eff, b + d));
    for (const x of seen) {
      const p = SET6[x.vv]!;
      expect(x.freq, `voice ${x.vv}: cutoff`).toBe(offset(base.freq, scaled(PROFILE.cutoff[p]!, 127)));
      expect(x.env, `voice ${x.vv}: env amount`).toBe(offset(base.env, scaled(PROFILE.env[p]!, 127)));
      expect(x.vol, `voice ${x.vv}: level`).toBe(offset(base.vol, scaled(PROFILE.level[p]!, 127)));
      expect(x.drive, `voice ${x.vv}: drive`).toBe(offset(base.drive, scaled(PROFILE.drive[p]!, 127)));
      expect(Math.abs(x.fine - scaled(PROFILE.cents[p]!, 127)), `voice ${x.vv}: pitch within the drift`).toBeLessThanOrEqual(DRIFT127);
    }
    // the spread of the six voices' pitch: 3.5 times the profiles' (8.2 cents at 36, 28.7 at 127)
    const spread127 = Math.max(...seen.map((x) => x.fine)) - Math.min(...seen.map((x) => x.fine));
    report.spread127 = spread127;
    expect(spread127, 'ANALOG 127: the pitch spread of 6 voices (1/100 cent)').toBeGreaterThanOrEqual(scaled(820, 127) - 2 * DRIFT127);
    for (let i = 0; i < 6; i++) expect(seen[i + 6]!.freq, 'the same offsets on the next round').toBe(seen[i]!.freq);
    // the DSP plays the fine pitch: voice 5's step against the stock step
    const s5 = report.step5 as { step: number; fine: number };
    const cents5 = 1200 * Math.log2(s5.step / base.step);
    report.cents5 = cents5;
    expect(Math.abs(cents5 - s5.fine / 100), 'the voice plays its fine pitch (cents)').toBeLessThan(0.05);

    // 1b. ANALOG 36: today's 127 before the scale, the profiles themselves (within the drift and the truncation).
    await ctl(rt, 'vp_analog', 0, 36);
    const at36: { vv: number; fine: number; drive: number }[] = [];
    for (let i = 0; i < 6; i++) {
      await settle(60);
      at36.push({ vv: await vvOf(rt, 0), fine: await fine(rt, 0), drive: await sound(rt, 0, 0x5c) });
      await sendNoteOff(rt, 1, 60);
      await rt.ui.wait({ ms: 30, why: 'off' });
    }
    const spread36 = Math.max(...at36.map((x) => x.fine)) - Math.min(...at36.map((x) => x.fine));
    report.at36 = { at36, spread36 };
    for (const x of at36) {
      const p = SET6[x.vv]!;
      expect(Math.abs(x.fine - PROFILE.cents[p]!), `ANALOG 36, voice ${x.vv}: about the profile's pitch`).toBeLessThanOrEqual(45 + 15);
      expect(Math.abs(x.drive - offset(base.drive, PROFILE.drive[p]!)), `ANALOG 36, voice ${x.vv}: about the profile's drive`).toBeLessThanOrEqual(8);
    }
    expect(Math.abs(spread36 - 820), 'ANALOG 36: the spread of the six profiles (8.2 cents, as 127 before)').toBeLessThanOrEqual(2 * 45 + 10);
    await ctl(rt, 'vp_analog', 0, 127);

    // 2. The drift: one held note, its fine pitch sampled for 2 s moves slowly, by at most about 3 cents in all.
    await settle(60);
    const drift: number[] = [];
    for (let i = 0; i < 20; i++) {
      drift.push(await fine(rt, 0));
      await rt.ui.wait({ ms: 100, why: 'the drift moves' });
    }
    await sendNoteOff(rt, 1, 60);
    const range = Math.max(...drift) - Math.min(...drift);
    const jump = Math.max(...drift.slice(1).map((v, i) => Math.abs(v - drift[i]!)));
    report.drift = { drift, range, jump };
    expect(range, 'the drift moves').toBeGreaterThan(0);
    expect(range, 'by at most about 3 cents').toBeLessThanOrEqual(2 * DRIFT127);
    expect(jump, 'slowly').toBeLessThan(70);

    // 3. BACKTRACK with VOICES 4: three held notes on virtual voices 0, 1, 2; the second let go; the next note takes 1 (the lowest free).
    await setVoices(rt, 0, 4);
    await ctl(rt, 'vp_vcm', 0, 0x86);
    await notes(rt, 1, [60, 64, 67], true, 20);
    const held = (await pool(rt)).log.slice(-3);
    const heldVv = [];
    for (const l of held) heldVv.push(await vvOf(rt, l.slot));
    await sendNoteOff(rt, 1, 64);
    await rt.ui.wait({ ms: 30, why: 'the second note let go' });
    await settle(71);
    const nk = (await pool(rt)).log.at(-1)!.slot;
    const back = await vvOf(rt, nk);
    report.backtrack = { heldVv, back };
    expect(heldVv, 'backtrack: the lowest free virtual voices').toEqual([0, 1, 2]);
    expect(back, 'the next note takes the freed voice 1').toBe(1);
    await notes(rt, 1, [60, 67, 71], false);
    await rt.ui.wait({ ms: 200, why: 'the releases' });

    // 4. With PARA: a paired note gets its own pitch offset; the shared filter keeps the host voice's.
    await ctl(rt, 'vp_vcm', 0, 6);
    await setVoices(rt, 0, 2);
    await setPara(rt, 0, PARA.time);
    await notes(rt, 1, [60, 72, 61], true, 20);
    const pl = (await pool(rt)).log.at(-1)!;
    const k = pl.slot;
    const hostVv = await vvOf(rt, k);
    const g3 = await sound(rt, k, 0x14 + 6);
    const fine2 = ((g3 << 16) >> 16) >> 1;
    const fine1 = await fine(rt, k);
    const freqK = await sound(rt, k, 0x22);
    report.para = { pl, hostVv, fine1, fine2, freqK };
    expect(pl.how, 'the third note pairs').toBe(3);
    expect(g3 & 1, 'the second note is on').toBe(1);
    expect(fine2, 'the second note has its own pitch offset').not.toBe(fine1);
    expect(freqK, "the voice's filter carries the host voice's cutoff").toBe(offset(base.freq, scaled(PROFILE.cutoff[SET6[hostVv]!]!, 127)));
    await notes(rt, 1, [60, 72, 61], false);
    await rt.ui.wait({ ms: 200, why: 'the releases' });

    // 4b. RANDOM (0x40; the count is ignored): every note draws its own offsets, each within the span of the profiles.
    await setPara(rt, 0, PARA.off);
    await setVoices(rt, 0, 1);
    await ctl(rt, 'vp_vcm', 0, 0x46);
    const drawn: { freq: number; env: number; vol: number; drive: number; fine: number }[] = [];
    for (let i = 0; i < 12; i++) {
      await settle(60);
      const k = (await pool(rt)).log.at(-1)!.slot; // the slots of the sections above are still in their release: the note takes any of them
      drawn.push({ freq: await sound(rt, k, 0x22), env: await sound(rt, k, 0x26), vol: await sound(rt, k, 0x50), drive: await sound(rt, k, 0x5c), fine: await fine(rt, k) });
      await sendNoteOff(rt, 1, 60);
      await rt.ui.wait({ ms: 30, why: 'off' });
    }
    report.random = drawn;
    console.log(`VPRANDOM ${JSON.stringify(drawn)}`);
    const within = (v: number, b: number, span: number[], what: string) => {
      expect(v, `RANDOM: ${what} not under the span`).toBeGreaterThanOrEqual(offset(b, scaled(Math.min(...span), 127)));
      expect(v, `RANDOM: ${what} not over the span`).toBeLessThanOrEqual(offset(b, scaled(Math.max(...span), 127)));
    };
    for (const x of drawn) {
      within(x.freq, base.freq, PROFILE.cutoff, 'cutoff');
      within(x.env, base.env, PROFILE.env, 'env amount');
      within(x.vol, base.vol, PROFILE.level, 'level');
      within(x.drive, base.drive, PROFILE.drive, 'drive');
      expect(x.fine, 'RANDOM: pitch not under the span (and the drift)').toBeGreaterThanOrEqual(scaled(Math.min(...PROFILE.cents), 127) - DRIFT127);
      expect(x.fine, 'RANDOM: pitch not over the span (and the drift)').toBeLessThanOrEqual(scaled(Math.max(...PROFILE.cents), 127) + DRIFT127);
    }
    expect(new Set(drawn.map((x) => x.drive)).size, 'RANDOM: the drive differs from note to note (the cutoff is clamped at its top)').toBeGreaterThanOrEqual(10);
    expect(new Set(drawn.map((x) => x.fine)).size, 'RANDOM: the pitch differs from note to note').toBeGreaterThanOrEqual(10);

    // 5. ANALOG 0 again (still RANDOM): the stock words, no fine pitch.
    await ctl(rt, 'vp_analog', 0, 0);
    await settle(60);
    const off = { freq: await sound(rt, 0, 0x22), vol: await sound(rt, 0, 0x50), magic: await sound(rt, 0, 0x14), step: await step(rt, 0) };
    report.off = off;
    await sendNoteOff(rt, 1, 60);
    expect(off.freq, 'ANALOG 0: the stock cutoff').toBe(base.freq);
    expect(off.vol, 'ANALOG 0: the stock level').toBe(base.vol);
    expect(off.magic, 'ANALOG 0: no words for the DSP').toBe(base.magic);
    expect(off.step, 'ANALOG 0: the stock step').toBe(base.step);
    await ctl(rt, 'vp_vcm', 0, 6);
    record(kit.artifacts, 'voice-pool-analog', report);
    console.log(`VPANALOG ${JSON.stringify(report)}`);
    await rt.session.expectNoFault('ANALOG');
  },
  1_200_000,
);


test(
  'DT2 1.17 release-first across AMP REL: a slot is releasing while the DSP envelope sounds, free once it is below -60 dB',
  async () => {
    const rt = await loadSines('rel');
    const report: Record<string, unknown>[] = [];
    await setVoices(rt, 0, 16);
    const snd = async () => (await u32(rt, planSymbol(kit.plan, 'vp_snd'))) >>> 0;
    // mode 1 is ADSR (REL acts at the note-off), mode 0 AHD (the note-off does not end the hold and decay: REL has no effect)
    const cases: [number, number][] = [
      [0, 1],
      [8, 1],
      [16, 1],
      [32, 1],
      [64, 1],
      [96, 1],
      [127, 1],
      [32, 0],
      [127, 0],
    ];
    for (const [rel, mode] of cases) {
      await setAmp(rt, rel, mode);
      const relWord = await sound(rt, 0, 0x46);
      const modeWord = await sound(rt, 0, 0x52);
      const pad = [...Array(16).keys()].map((i) => 48 + i);
      await notes(rt, 1, pad, true);
      await rt.ui.wait({ ms: 100, why: 'the 16 notes sound' });
      const log = (await pool(rt)).log.slice(-16);
      const slotOf = new Map(log.map((l) => [l.note, l.slot]));
      // two notes away from track 1's home slot (a free home slot goes first): y the older, let go second; x let go first
      const away = pad.filter((n) => slotOf.get(n) !== 0);
      const y = away[0]!;
      const x = away[1]!;
      const kx = slotOf.get(x)!;
      const ky = slotOf.get(y)!;
      expect((await snd()) >>> 16, 'the DSP reports the envelopes').toBe(0x5d01);
      await sendNoteOff(rt, 1, x);
      // the release of x: wait (bounded) until the DSP envelope is below -60 dB
      let silentMs = -1;
      for (let ms = 0; ms <= 6000; ms += 50) {
        if (!((await snd()) >> kx & 1)) {
          silentMs = ms;
          break;
        }
        await rt.ui.wait({ ms: 50, why: 'the release of the first note' });
      }
      await sendNoteOff(rt, 1, y);
      await rt.ui.wait({ ms: 10, why: 'the second release starts' });
      const ySounds = ((await snd()) >> ky) & 1;
      await sendNote(rt, 1, 90, 100);
      await rt.ui.wait({ ms: 30, why: 'the new note' });
      const took = (await pool(rt)).log.at(-1)!;
      const want = silentMs >= 0 ? kx : ky;
      report.push({ rel, mode, relWord, modeWord, silentMs, ySounds, kx, ky, took: took.slot, how: took.how });
      expect(took.slot, `REL ${rel} mode ${mode}: ${silentMs >= 0 ? 'the silent slot is free and goes first' : 'both release: the oldest note'}`).toBe(want);
      expect(took.how, 'no held note cut').toBe(0);
      await notes(rt, 1, [...pad.filter((n) => n !== x && n !== y), 90], false);
      await rt.ui.wait({ ms: 100, why: 'the releases' });
    }
    console.log(`VPREL ${JSON.stringify(report)}`);
    record(kit.artifacts, 'voice-pool-rel', report);
    const t = (r: number, mode = 1) => report.find((c) => c.rel === r && c.mode === mode)!.silentMs as number;
    expect(t(0), 'REL 0: silent at once').toBeGreaterThanOrEqual(0);
    expect(t(0), 'REL 0: within 200 ms').toBeLessThan(200);
    expect(t(127), 'REL 127: never silent').toBe(-1);
    const adsr = [0, 8, 16, 32, 64].map((r) => t(r));
    for (let i = 1; i < adsr.length; i++) expect(adsr[i]!, `ADSR: a longer REL releases longer (${adsr.join(' ')})`).toBeGreaterThanOrEqual(adsr[i - 1]!);
    expect(t(32, 0), 'AHD: REL does not change the tail').toBe(t(127, 0));
    await setAmp(rt, 32, 0);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('REL sweep');
  },
  1_800_000,
);



test(
  'DT2 1.17 PARA velocity: a second note plays at its own velocity on the stock curve, without a click',
  async () => {
    const rt = await loadSines('para-vel');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    await setPara(rt, 0, PARA.time);
    const pair = async (name: string, vel2: number) => {
      const x = await capture(rt, name, async () => {
        await sendNote(rt, 1, 60, 127);
        await rt.ui.wait({ ms: 200, why: 'the first note' });
        await sendNote(rt, 1, 67, vel2);
        await rt.ui.wait({ ms: 300, why: 'both notes' });
      });
      await notes(rt, 1, [60, 67], false);
      await rt.ui.wait({ ms: 600, why: 'the releases' });
      const end = x.length;
      const a60 = tone(x, hzOf(HZ.t1, 60), end - 4800, end);
      const a67 = tone(x, hzOf(HZ.t1, 67), end - 4800, end);
      const join = Math.round(0.2 * RATE);
      return { a60, a67, ratio: a67 / a60, steady: maxStep(x, join - 4800, join - 960), around: maxStep(x, join - 960, join + 4800) };
    };
    const same = await pair('para-vel-127', 127);
    const soft = await pair('para-vel-40', 40);
    const want = 10 ** ((40 - 127) / 63); // stock: 40 dB from velocity 1 to 127, linear in dB (measured on single notes)
    const got = soft.ratio / same.ratio;
    console.log(`VPVEL ${JSON.stringify({ same, soft, want, got })}`);
    record(kit.artifacts, 'voice-pool-para-vel', { same, soft, want, got });
    expect(Math.abs(same.ratio - 1), 'velocity 127 on both: the same level').toBeLessThan(0.1);
    expect(Math.abs(got / want - 1), 'velocity 40 against 127: the stock ratio').toBeLessThan(0.1);
    expect(soft.around, 'no click when the soft note joins').toBeLessThan(soft.steady * 2 + 0.002);
    await setPara(rt, 0, PARA.off);
    await rt.session.expectNoFault('PARA velocity');
  },
  900_000,
);

/** The level of the sine of `hz` in x around every `hop` samples: Goertzel over `win` samples (2400: 50 ms, whole cycles of 220 and 440 Hz). */
function envelope(x: Float32Array, hz: number, win = 2400, hop = 240): number[] {
  const out: number[] = [];
  for (let i = 0; i + win <= x.length; i += hop) out.push(tone(x, hz, i, i + win));
  return out;
}
/** The envelope from the hop where it first passes `at` of its peak, over `n` hops, as a share of the peak. */
function shape(env: number[], n: number, at = 0.25): number[] {
  const peak = Math.max(...env);
  const i0 = env.findIndex((v) => v >= at * peak);
  return env.slice(i0, i0 + n).map((v) => v / peak);
}
const worst = (a: number[], b: number[]) => Math.max(...a.map((v, i) => Math.abs(v - (b[i] ?? 0))));
/** AMP ATK, DEC, SUS, REL (CC 79, 81, 82, 83) and the mode (CC 87: 0 AHD, 127 ADSR) of track 1. */
async function setAdsr(rt: Rt, atk: number, dec: number, sus: number, rel: number, adsr: boolean) {
  for (const [cc, v] of [[79, atk], [81, dec], [82, sus], [83, rel], [87, adsr ? 127 : 0]] as const) await sendCc(rt, 1, cc, v);
  await rt.ui.wait({ ms: 200, why: 'the smoothed values reach the frame' });
}

test(
  'DT2 1.17 PARA amp envelopes: each note of a pair has its own (the stock curve, ADSR and AHD), a second note let go fades alone and frees its place, a second note held sounds on after the first',
  async () => {
    const rt = await loadSines('para-env');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const report: Record<string, unknown> = {};
    const LOW = 48; // the first note: 220 Hz; the second note (60) is 440 Hz
    const hz = (n: number) => hzOf(HZ.t1, n);
    const HOPS = 190; // 950 ms from the onset
    for (const adsr of [true, false]) {
      const mode = adsr ? 'adsr' : 'ahd';
      await setAdsr(rt, 48, 56, 64, 40, adsr);
      // the stock curve: one note 60 on a stock voice, 400 ms held, then its release
      await setPara(rt, 0, PARA.off);
      const stock = await capture(rt, `env-stock-${mode}`, async () => {
        await sendNote(rt, 1, 60, 100);
        await rt.ui.wait({ ms: 400, why: 'the note' });
        await sendNoteOff(rt, 1, 60);
        await rt.ui.wait({ ms: 900, why: 'its release' });
      });
      await rt.ui.wait({ ms: 1500, why: 'the tail' });
      // the same note as the second note of a voice whose first note (220 Hz) is held all the time
      await setPara(rt, 0, PARA.time);
      await sendNote(rt, 1, LOW, 100);
      await rt.ui.wait({ ms: 3500, why: 'the first note reaches its sustain' });
      const k = (await pool(rt)).log.at(-1)!.slot;
      const pair = await capture(rt, `env-pair-${mode}`, async () => {
        await rt.ui.wait({ ms: 100, why: 'the first note alone' });
        await sendNote(rt, 1, 60, 100);
        await rt.ui.wait({ ms: 400, why: 'the note' });
        await sendNoteOff(rt, 1, 60);
        await rt.ui.wait({ ms: 900, why: 'its release' });
      });
      const how = (await pool(rt)).log.at(-1)!;
      const p1 = await pool(rt);
      const a = shape(envelope(stock, hz(60)), HOPS);
      const b = shape(envelope(pair, hz(60)), HOPS);
      const low = envelope(pair, hz(LOW));
      const lowHeld = adsr ? Math.min(...low.slice(10)) / Math.max(...low) : 1;
      const join = Math.round(0.1 * RATE);
      const clicks = { steady: maxStep(pair, 480, join - 480), join: maxStep(pair, join - 480, join + 4800), leave: maxStep(pair, join + 0.4 * RATE - 2400, join + 0.4 * RATE + 4800) };
      const peaks = { stock: Math.max(...envelope(stock, hz(60))), pair: Math.max(...envelope(pair, hz(60))) };
      const r = { how, diff: worst(a, b), a: a.filter((_, i) => i % 10 === 0), b: b.filter((_, i) => i % 10 === 0), lowHeld, clicks, peaks, gate: p1.gate[k], pairOn: p1.pair[k] };
      report[mode] = r;
      console.log(`VPENV ${mode} ${JSON.stringify(r)}`);
      expect(how.how, `${mode}: the note pairs`).toBe(3);
      expect(how.slot, `${mode}: onto the first note's voice`).toBe(k);
      expect(a.length, `${mode}: the stock note's curve`).toBe(HOPS);
      expect(r.diff, `${mode}: the second note follows the stock envelope's curve (share of the peak, 950 ms)`).toBeLessThan(0.05);
      expect(b.at(-1)!, `${mode}: the second note fades on its own (AHD: its decay)`).toBeLessThan(adsr ? 0.15 : 0.6);
      expect(p1.gate[k], `${mode}: the voice is still held by the first note`).toBe(1);
      if (adsr) expect(lowHeld, 'adsr: the first note keeps sounding while the second fades (0.75 under a second note at full level)').toBeGreaterThan(0.7);
      expect(clicks.join, `${mode}: no click when the second note joins`).toBeLessThan(clicks.steady * 2 + 0.002);
      expect(clicks.leave, `${mode}: no click when the second note is let go`).toBeLessThan(clicks.steady * 2 + 0.002);
      await sendNoteOff(rt, 1, LOW);
      await rt.ui.wait({ ms: 2500, why: 'the tail' });
    }

    // A second note whose release has reached silence gives its place back: the next note pairs there, nothing is stolen or replaced.
    await setAdsr(rt, 0, 56, 100, 16, true);
    await sendNote(rt, 1, LOW, 100);
    await rt.ui.wait({ ms: 100, why: 'the first note' });
    const k = (await pool(rt)).log.at(-1)!.slot;
    await sendNote(rt, 1, 60, 100);
    await rt.ui.wait({ ms: 100, why: 'the second note' });
    expect((await pool(rt)).pair[k], 'the voice carries a second note').toBe(1);
    await sendNoteOff(rt, 1, 60);
    let waited = 0;
    while ((await pool(rt)).pair[k] && waited++ < 40) await rt.ui.wait({ ms: 50, why: "the second note's release" });
    const freed = await pool(rt);
    const s0 = await stats(rt);
    await sendNote(rt, 1, 64, 100);
    await rt.ui.wait({ ms: 100, why: 'the next note' });
    const next = (await pool(rt)).log.at(-1)!;
    report.free = { waited, gate: freed.gate[k], pair: freed.pair[k], next, steals: (await stats(rt))[1]! - s0[1]! };
    expect(freed.pair[k], 'the second note ended with its own release (REL 16: 200 ms)').toBe(0);
    expect(waited, 'well before the voice ends').toBeLessThan(20);
    expect(freed.gate[k], 'the first note still holds the voice').toBe(1);
    expect(next.how, 'the next note pairs').toBe(3);
    expect(next.slot, 'onto the same voice').toBe(k);
    expect((await stats(rt))[1]! - s0[1]!, 'nothing was stolen').toBe(0);

    // The second note held after the first is let go: the first fades with its own release, the second sounds on at its level; the voice
    // stays open until the second note's envelope has ended too.
    await setAdsr(rt, 0, 56, 100, 24, true);
    await rt.ui.wait({ ms: 100, why: 'both notes at their sustain' });
    const held = await capture(rt, 'env-held', async () => {
      await rt.ui.wait({ ms: 200, why: 'both notes' });
      await sendNoteOff(rt, 1, LOW);
      await rt.ui.wait({ ms: 1200, why: 'the first note let go' });
    });
    const ph = await pool(rt);
    const e1 = envelope(held, hz(LOW));
    const e2 = envelope(held, hz(64));
    const lowLeft = e1.at(-1)! / e1[0]!;
    const highLeft = Math.min(...e2) / e2[0]!;
    const off = Math.round(0.2 * RATE);
    const heldClicks = { steady: maxStep(held, 480, off - 480), off: maxStep(held, off - 480, off + 9600) };
    await sendNoteOff(rt, 1, 64);
    let tail = 0;
    while (((await pool(rt)).pair[k] || ((await pool(rt)) as Pool).gate[k]) && tail++ < 60) await rt.ui.wait({ ms: 50, why: "the second note's release" });
    const end = await pool(rt);
    const snd = (await u32(rt, planSymbol(kit.plan, 'vp_snd'))) >>> 0;
    report.held = { gate: ph.gate[k], pair: ph.pair[k], lowLeft, highLeft, heldClicks, tail, endGate: end.gate[k], endPair: end.pair[k], snd: snd.toString(16) };
    console.log(`VPENV held ${JSON.stringify(report.held)} free ${JSON.stringify(report.free)}`);
    expect(ph.gate[k], 'the voice is held by the second note').toBe(1);
    expect(lowLeft, 'the first note has faded with its own release').toBeLessThan(0.05);
    expect(highLeft, 'the second note sounds on at its level').toBeGreaterThan(0.85);
    expect(heldClicks.off, 'no click when the first note is let go').toBeLessThan(heldClicks.steady * 2 + 0.002);
    expect(end.gate[k], 'the voice is let go with the second note').toBe(0);
    expect(end.pair[k], 'the second note has ended').toBe(0);
    await rt.ui.wait({ ms: 1500, why: 'the tail' });
    expect(((await u32(rt, planSymbol(kit.plan, 'vp_snd'))) >> k) & 1, "the voice is free after both notes' releases").toBe(0);

    record(kit.artifacts, 'voice-pool-para-env', report);
    await setPara(rt, 0, PARA.off);
    await rt.session.expectNoFault('PARA envelopes');
  },
  1_200_000,
);

test(
  "DT2 1.17 the envelope report stays out of the Overbridge rows: header +0x08 of the reply, the rows are the stock audio words",
  async () => {
    const rt = await loadSines('rows');
    // a reply word as the ColdFire reads it (core/dsp-link's dl_diag): the low half first
    const rec = async (off: number) => {
      const w = await u32(rt, REC + off);
      return ((w >>> 16) | (w << 16)) >>> 0;
    };
    // silent: the rows' effect-bus pairs 11 and 12 (+0x44, +0x48) of rows 17 to 31 are the stock silence; the report is in the header
    const idleRows: number[] = [];
    for (let r = 17; r < 32; r++) idleRows.push(await rec(0x1c + 0x54 * r + 0x44), await rec(0x1c + 0x54 * r + 0x48));
    const idleHead = await rec(0x08);
    expect(idleHead >>> 16, 'the report word in the header').toBe(0x5d01);
    expect(idleRows, 'rows 17 to 31: the stock (silent) effect-bus samples, no report word').toEqual(Array(30).fill(0));
    // playing: the report sees the note; no row word of the record carries the report's pattern
    await setVoices(rt, 0, 4);
    await notes(rt, 1, [60, 64, 67], true);
    await rt.ui.wait({ ms: 100, why: 'the chord sounds' });
    const head = await rec(0x08);
    let hits = 0;
    for (let off = 0x1c; off < 0xa9c; off += 4) if ((await rec(off)) >>> 16 === 0x5d01) hits++;
    await notes(rt, 1, [60, 64, 67], false);
    console.log(`VPROWS ${JSON.stringify({ idleHead: idleHead.toString(16), head: head.toString(16), hits })}`);
    expect(head >>> 16, 'the report word in the header').toBe(0x5d01);
    expect(head & 0xffff, 'the sounding slots are reported').not.toBe(0);
    expect(hits, 'no row word carries the report').toBe(0);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('rows');
  },
  900_000,
);

/** The amp envelope of voice v in the DSP (engine 0x2412c8 + 0xd604, one 11-word record per voice; docs/plans/voice-pool.md section 4): word 7
 * the stage (3 sustain, 4 release, 5 done), word 10 the level (negated, -1 full). */
async function ampEnv(rt: Rt, v: number): Promise<{ stage: number; level: number }> {
  const b = await dspBytes(rt.session, 0x24e8cc + 0x2c * v, 0x2c);
  return { stage: b.readInt32LE(28), level: Math.abs(b.readFloatLE(40)) };
}
/** AMP REL (CC 83) and the AMP envelope mode (CC 87: 0 AHD, 1 ADSR) of track 1 over its MIDI channel; the ColdFire smooths the value into the frame. */
async function setAmp(rt: Rt, rel: number, mode: number) {
  await sendCc(rt, 1, 83, rel);
  await sendCc(rt, 1, 87, mode ? 127 : 0);
  await rt.ui.wait({ ms: 200, why: 'the smoothed value reaches the frame' });
}

// KEYBOARD mode trig keys and their notes (the default octave): the upper row's TRIG 1, 4 and 8 play nothing.
const KEYS: Record<number, number> = { 2: 61, 3: 63, 5: 66, 6: 68, 7: 70, 9: 60, 10: 62, 11: 64, 12: 65, 13: 67, 14: 69, 15: 71, 16: 72 };
const ALL_KEYS = Object.keys(KEYS).map(Number);

test(
  'DT2 1.17 KEYBOARD on a pool track: no stuck note in any release order (the stock key stack), 16 notes at once, steals only past 16 (32 with PARA)',
  async () => {
    const rt = await loadSines('keys');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const report: Record<string, unknown> = {};
    const key = async (k: number, down: boolean, ms = 20) => {
      await rt.session.client.inputButton(button(`TRIG ${k}`), down);
      await rt.ui.wait({ ms, why: down ? 'the key is held' : 'the key is let go' });
    };
    const keys = async (ks: number[], down: boolean, ms = 20) => {
      for (const k of ks) await key(k, down, ms);
    };
    const snd = async () => (await u32(rt, planSymbol(kit.plan, 'vp_snd'))) & 0xffff;
    const t1Hz = (n: number) => hzOf(HZ.t1, n);
    // After the release tails: no slot gated, no envelope above -60 dB (the DSP's own stage and level of every voice pair), no track 1 tone.
    const silent = async (what: string, notes: number[], tracks1Only = false) => {
      await rt.ui.wait({ ms: 600, why: 'the release tails end' });
      const p = await pool(rt);
      const x = await capture(rt, `silent-${what}`, async () => {
        await rt.ui.wait({ ms: 100, why: 'what still sounds' });
      });
      const envs = [];
      for (let k = 0; k < 16; k++) envs.push(await ampEnv(rt, 2 * k));
      const loud = notes.map((n) => tone(x, t1Hz(n), 0, x.length)).filter((a) => a > 0.001).length;
      const mine = (k: number) => !tracks1Only || p.owner[k] === 0;
      const gated = p.gate.filter((g, k) => g && mine(k)).length;
      const sounding = envs.filter((e, k) => mine(k) && e.stage < 5 && e.level > 0.001).length;
      report[`silent-${what}`] = { gate: p.gate, owner: p.owner, envs, snd: await snd(), loud };
      expect(gated, `${what}: no slot held after the keys are let go`).toBe(0);
      expect(sounding, `${what}: no amp envelope still sounds after the release`).toBe(0);
      expect(loud, `${what}: no note of track 1 sounds on`).toBe(0);
      if (!tracks1Only) expect(await snd(), `${what}: the DSP reports no sounding slot`).toBe(0);
    };

    await setAmp(rt, 16, 1); // ADSR: a held key sustains until its note-off, then a 200 ms tail
    await setVoices(rt, 0, 16);
    await rt.ui.tap('KEYBOARD', { until: { ms: 200, why: 'the keyboard view' } });

    // 1. Chords let go in every order: the stock keyboard sends a note-on for the key held before the one let go (its mono key stack); the
    // pool keeps that key on its voice instead of starting a second one, which its one note-off would leave held.
    const chord = [9, 11, 13];
    const before = await stats(rt);
    for (const order of [[9, 11, 13], [13, 11, 9], [11, 9, 13], [13, 9, 11]]) {
      await keys(chord, true);
      const held = await pool(rt);
      await keys(order, false, 40);
      report[`order-${order.join('')}`] = { held: held.gate };
      expect(held.gate.filter((g) => g).length, 'three keys hold three slots').toBe(3);
    }
    const after = await stats(rt);
    expect(after[0]! - before[0]!, 'four chords start 12 notes, no key-stack note starts a voice').toBe(12);
    await silent('orders', chord.map((k) => KEYS[k]!));

    // 2. Fast re-strikes of one key, a key struck again while others are held, overlapping chords.
    for (let i = 0; i < 6; i++) {
      await key(9, true, 1);
      await key(9, false, 1);
    }
    await keys([9, 11], true);
    for (let i = 0; i < 4; i++) {
      await key(13, true, 2);
      await key(13, false, 2);
    }
    await key(11, false, 1);
    await key(11, true, 1);
    await keys([11, 9], false, 5);
    await keys([9, 11, 13], true);
    await keys([10, 12], true);
    await keys([9, 11, 13], false);
    await keys([14, 16], true, 3);
    await keys([12, 16, 10, 14], false, 3);
    await silent('restrike', ALL_KEYS.map((k) => KEYS[k]!));

    // 3. ANALOG on: the same chords and orders.
    await ctl(rt, 'vp_analog', 0, 64);
    await keys(ALL_KEYS, true, 5);
    await keys([...ALL_KEYS].reverse(), false, 5);
    await keys(chord, true);
    await keys([13, 9, 11], false);
    await ctl(rt, 'vp_analog', 0, 0);
    await silent('analog', ALL_KEYS.map((k) => KEYS[k]!));

    // 3b. The settings of the hardware report: VOICES 16, PARA TIME, ANALOG 127. 13 keys fit in the 16 voices: none pairs, none steals.
    await setPara(rt, 0, PARA.time);
    await ctl(rt, 'vp_analog', 0, 127);
    const sr = await stats(rt);
    const nr = (await pool(rt)).log.length;
    await keys(ALL_KEYS, true, 5);
    const pr = await pool(rt);
    report.reported = { gate: pr.gate, pair: pr.pair, hows: pr.log.slice(-13).map((l) => l.how) };
    expect(pr.gate.filter((g) => g).length, 'reported settings: 13 keys on 13 voices').toBe(13);
    expect(pr.pair, 'reported settings: no key pairs while voices are free').toEqual(Array(16).fill(0));
    await keys([...ALL_KEYS].reverse(), false, 5);
    for (const order of [[9, 11, 13], [13, 11, 9], [11, 13, 9]]) {
      await keys(chord, true);
      await keys(order, false, 20);
    }
    await keys([9, 11], true);
    for (let i = 0; i < 4; i++) {
      await key(13, true, 1);
      await key(13, false, 1);
    }
    await keys([11, 9], false, 5);
    expect((await stats(rt))[1]! - sr[1]!, 'reported settings: no steal').toBe(0);
    void nr;
    await silent('reported', ALL_KEYS.map((k) => KEYS[k]!));
    await ctl(rt, 'vp_analog', 0, 0);
    await setPara(rt, 0, PARA.off);

    // 4. 16 notes at once: the 13 keys and three MIDI notes, every one on its own slot at its own pitch and audible; the 17th note steals one.
    const midi = [48, 50, 52];
    const all16 = [...ALL_KEYS.map((k) => KEYS[k]!), ...midi];
    const s0 = await stats(rt);
    const full = await capture(rt, 'keys-16', async () => {
      await keys(ALL_KEYS, true, 5);
      await notes(rt, 1, midi, true);
      await rt.ui.wait({ ms: 300, why: 'the 16 notes sound' });
    });
    const p16 = await pool(rt);
    const s16 = await stats(rt);
    const words = await settledWords(rt, [...Array(16).keys()], (w) => new Set(w.map((x) => x.pitch)).size === 16);
    const tones16 = all16.map((n) => tone(full, t1Hz(n), full.length - 9600, full.length));
    report.full = { gate: p16.gate, owner: p16.owner, pitches: words.map((w) => w.pitch >> 8), tones16, steals: s16[1]! - s0[1]! };
    expect(p16.gate, 'all 16 slots held').toEqual(Array(16).fill(1));
    expect(p16.owner, 'all by track 1').toEqual(Array(16).fill(0));
    expect(words.map((w) => w.pitch >> 8).sort((a, b) => a - b), 'the 16 slots play the 16 notes').toEqual([...all16].sort((a, b) => a - b));
    for (const [i, a] of tones16.entries()) expect(a, `note ${all16[i]} sounds`).toBeGreaterThan(0.002);
    expect(s16[1]! - s0[1]!, 'no steal up to 16 notes').toBe(0);
    await sendNote(rt, 1, 53, 100);
    await rt.ui.wait({ ms: 30, why: 'the 17th note' });
    expect((await stats(rt))[1]! - s16[1]!, 'the 17th note steals one').toBe(1);
    await keys([...ALL_KEYS].reverse(), false, 5);
    await notes(rt, 1, [...midi, 53], false);
    await silent('16', [...all16, 53]);

    // 5. PARA TIME: 32 notes (13 keys, 19 MIDI notes) pair onto the 16 voices without a steal, the 33rd steals; the keys let go in reverse.
    await setPara(rt, 0, PARA.time);
    const midi19 = [...Array(19).keys()].map((i) => 36 + i);
    const s1 = await stats(rt);
    await notes(rt, 1, midi19.slice(0, 3), true);
    await keys(ALL_KEYS, true, 5);
    await notes(rt, 1, midi19.slice(3), true);
    await rt.ui.wait({ ms: 100, why: 'the 32 notes sound' });
    const p32 = await pool(rt);
    const s32 = await stats(rt);
    report.para32 = { gate: p32.gate, pair: p32.pair, steals: s32[1]! - s1[1]! };
    expect(p32.pair, 'every voice carries a second note').toEqual(Array(16).fill(1));
    expect(s32[1]! - s1[1]!, 'no steal up to 32 notes').toBe(0);
    await sendNote(rt, 1, 90, 100);
    await rt.ui.wait({ ms: 30, why: 'the 33rd note' });
    expect((await stats(rt))[1]! - s32[1]!, 'the 33rd note steals one').toBe(1);
    await keys([...ALL_KEYS].reverse(), false, 5);
    await notes(rt, 1, [...midi19, 90], false);
    await silent('para32', [...ALL_KEYS.map((k) => KEYS[k]!), ...midi19, 90]);
    expect((await pool(rt)).pair, 'no second note left').toEqual(Array(16).fill(0));
    // PARA DIST on 4 voices: the key stack's note-ons find their keys among first and second notes.
    await setVoices(rt, 0, 4);
    await setPara(rt, 0, PARA.dist);
    for (const order of [[...ALL_KEYS].reverse(), ALL_KEYS, [11, 2, 16, 9, 5, 13, 3, 15, 6, 10, 7, 12, 14]]) {
      await keys(ALL_KEYS.slice(0, 8), true, 5);
      await keys(order.filter((k) => ALL_KEYS.slice(0, 8).includes(k)), false, 5);
    }
    await silent('para-dist', ALL_KEYS.map((k) => KEYS[k]!));
    await setPara(rt, 0, PARA.off);
    // track 1 reserves 15, track 2 its one voice, the other tracks DYN (none left for them)
    await setPool(rt, [15, 1, ...Array(14).fill(DYN)]);

    // 6. The sequencer running, track 2 playing its trigs (VOICES 1, its reserved voice) while track 1's keys hold 13 voices: no held key is cut,
    // every key releases.
    await rt.ui.tap('KEYBOARD', { until: { ms: 100, why: 'the step view' } });
    await rt.ui.tap('TRIG 2', { until: { ms: 100, why: 'track 2' }, held: 'TRK' });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    for (const s of [1, 3, 5, 7, 9, 11, 13, 15]) await rt.ui.tap(`TRIG ${s}`, { until: { ms: 30, why: 'a trig' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    await rt.ui.tap('TRIG 1', { until: { ms: 100, why: 'track 1' }, held: 'TRK' });
    await rt.ui.tap('PLAY', { until: { ms: 300, why: 'the pattern plays' } });
    await rt.ui.tap('KEYBOARD', { until: { ms: 200, why: 'the keyboard view' } });
    const s2 = await stats(rt);
    const n2 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    await keys(ALL_KEYS, true, 5);
    await rt.ui.wait({ ms: 1500, why: 'track 2 plays its trigs under the held keys' });
    const pk = await pool(rt);
    const ps = await stats(rt);
    const t2Starts = (await pool(rt)).log.filter((l) => l.track === 1 && l.block > 0).length;
    report.seq = { gate: pk.gate, owner: pk.owner, steals: ps[1]! - s2[1]!, starts: (await u32(rt, planSymbol(kit.plan, 'vp_log_n'))) - n2, t2Starts };
    expect(pk.owner.filter((o, k) => o === 0 && pk.gate[k]).length, 'the 13 keys hold 13 slots').toBe(13);
    expect(t2Starts, 'track 2 plays').toBeGreaterThan(0);
    expect(ps[1]! - s2[1]!, 'no held note is cut (14 notes in 16 voices)').toBe(0);
    await keys([...ALL_KEYS].reverse(), false, 7);
    await keys(chord, true);
    await keys([13, 9, 11], false, 30);
    await silent('seq', ALL_KEYS.map((k) => KEYS[k]!), true);
    await rt.ui.tap('KEYBOARD', { until: { ms: 100, why: 'the step view' } });
    await rt.ui.tap('STOP', { until: { ms: 100, why: 'stopped' } });

    record(kit.artifacts, 'voice-pool-keys', report);
    console.log(`VPKEYS ${JSON.stringify(report)}`);
    await setPool(rt, Array(16).fill(1));
    await rt.session.expectNoFault('keyboard pool');
  },
  1_200_000,
);

/** The largest |sample| of x in [from, to). */
function peakOf(x: Float32Array, from: number, to: number): number {
  let m = 0;
  for (let i = Math.max(0, from); i < Math.min(to, x.length); i++) m = Math.max(m, Math.abs(x[i]!));
  return m;
}

test(
  'DT2 1.17 PARA with OVERDRIVE: a note that pairs onto a voice at a low level (its sustain) is never louder than the same note alone',
  async () => {
    const rt = await loadSines('para-drive');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const LOW = 48;
    // OVERDRIVE of track 1 up: the knob of the FX page whose turn raises the sound block's +0x5c (src/analog.c)
    const driveWord = async () => (await dspBytes(rt.session, DSP_FRAME + 0xda + 0x5c, 2)).readUInt16LE(0);
    // OVER is knob B of the FX page; a steady turn (the stock encoder drops slow single events)
    await rt.ui.tap('FX', { until: { ms: 300, why: 'the FX page' } });
    for (let i = 0; i < 60 && (await driveWord()) < 0x7000; i++) {
      await rt.session.client.inputTurn(encoder('ENC B'), 8);
      await rt.ui.wait({ ms: 30, why: 'a steady turn' });
    }
    await rt.ui.wait({ ms: 200, why: 'the value reaches the frame' });
    await setAdsr(rt, 0, 40, 20, 16, true); // a short decay to a low sustain: the voice is far below full level when the pair forms
    expect(await driveWord(), 'OVERDRIVE is up in the frame').toBeGreaterThanOrEqual(0x7000);
    const join = Math.round(0.1 * RATE);
    const peaks = (x: Float32Array) => {
      const out: number[] = [];
      for (let i = join - 480; i < join + 0.05 * RATE; i += 32) out.push(peakOf(x, i, i + 32));
      return out;
    };
    // the reference: the note alone on a stock voice, through the same overdrive and envelope
    const single = await capture(rt, 'para-drive-single', async () => {
      await rt.ui.wait({ ms: 100, why: 'silence' });
      await sendNote(rt, 1, 60, 100);
      await rt.ui.wait({ ms: 300, why: 'the note' });
      await sendNoteOff(rt, 1, 60);
    });
    await rt.ui.wait({ ms: 800, why: 'the tail' });
    await setPara(rt, 0, PARA.time);
    await sendNote(rt, 1, LOW, 100);
    await rt.ui.wait({ ms: 2000, why: 'the first note is at its sustain' });
    const k = (await pool(rt)).log.at(-1)!.slot;
    const level = (await ampEnv(rt, 2 * k)).level;
    const x = await capture(rt, 'para-drive', async () => {
      await rt.ui.wait({ ms: 100, why: 'the first note alone' });
      await sendNote(rt, 1, 60, 100);
      await rt.ui.wait({ ms: 300, why: 'the pair' });
    });
    const how = (await pool(rt)).log.at(-1)!;
    await notes(rt, 1, [LOW, 60], false);
    await rt.ui.wait({ ms: 500, why: 'the tail' });
    const alone = peakOf(x, 480, join - 480); // the first note at its sustain
    const [a, b] = [peaks(single), peaks(x)];
    const top = Math.max(...a);
    const r = { how, level, alone, single: Math.max(...a), pair: Math.max(...b), over: (Math.max(...b) - alone) / top, a: a.map((v) => +(v / top).toFixed(3)), b: b.map((v) => +(v / top).toFixed(3)) };
    record(kit.artifacts, 'voice-pool-para-drive', r);
    console.log(`VPDRIVE ${JSON.stringify(r)}`);
    expect(how.how, 'the second note pairs').toBe(3);
    expect(level, 'the voice is well below full level when the pair forms').toBeLessThan(0.3);
    expect(top, 'the single note sounds').toBeGreaterThan(0.005);
    expect(r.over, 'in the 50 ms after the pair forms no block is louder than the note alone (over the first note)').toBeLessThan(1.05);
    await setPara(rt, 0, PARA.off);
    await rt.session.expectNoFault('para drive');
  },
  900_000,
);

test(
  'DT2 1.17 live recording of a held chord over four notes: one trig holds the whole chord (up to 16 notes, a note list) and plays it in one block; a neighbouring trig is left alone',
  async () => {
    const rt = await loadSines('rec-chord');
    await setVoices(rt, 0, 16);
    const STEP = (1500 * 60) / 120 / 4; // blocks per step at 120 BPM
    // chords of 16, 6, 8 and 12 notes on steps 2, 6, 10 and 14; step 11 holds a trig of its own (note 60), which stays.
    const chords = [16, 6, 8, 12].map((n, c) => Array.from({ length: n }, (_, i) => 24 + 24 * c + i));
    chords[1] = chords[1]!.map((n) => n + 14); // off note 60
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 12', { until: { ms: 30, why: 'a trig on step 11' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    await rt.ui.tap('PLAY', { until: { ms: 30, why: 'live recording starts' }, held: 'RECORD' });
    await rt.ui.wait({ ms: 179, why: 'the grid line of step 2 (measured: 200 ms lands 5/24 step after it, 174 ms 1/24 before)' });
    for (const chord of chords) {
      // one USB transfer: the notes of a chord arrive together (a note of its own takes 20 ms here, 12 of them two steps)
      await sendMidi(rt, chord.flatMap((n) => [0x90, n, 100]));
      await rt.ui.wait({ ms: 100, why: 'the chord is held' });
      await sendMidi(rt, chord.flatMap((n) => [0x80, n, 0]));
      await rt.ui.wait({ ms: 360, why: 'four steps on' });
    }
    await rt.ui.tap('STOP', { until: { ms: 100, why: 'stopped' } });
    await rt.ui.wait({ ms: 600, why: 'the tails' });
    const n0 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    // vp_log keeps 32 note starts: read it after steps 0 to 7 and again after the pattern's end
    await rt.ui.tap('PLAY', { until: { ms: 950, why: 'steps 0 to 7 play' } });
    const n1 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    const half = (await pool(rt)).log.slice(-(n1 - n0));
    await rt.ui.wait({ ms: 950, why: 'steps 8 to 15 play' });
    await rt.ui.tap('STOP', { until: { ms: 100, why: 'stopped' } });
    const n2 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    const log = [...half, ...(await pool(rt)).log.slice(-(n2 - n1))].filter((l) => l.track === 0);
    const report: Record<string, unknown> = {};
    for (const chord of chords) {
      const got = log.filter((l) => chord.includes(l.note));
      const blocks = got.map((l) => l.block);
      const r = { played: got.length, spread: Math.max(...blocks) - Math.min(...blocks) };
      report[`chord${chord.length}`] = r;
      const why = JSON.stringify(r);
      expect(got.map((l) => l.note).sort((a, b) => a - b), `${chord.length} notes: every note plays back once: ${why}`).toEqual(chord);
      expect(r.spread, `${chord.length} notes: from one trig, in one block: ${why}`).toBe(0);
    }
    const own = log.filter((l) => !chords.flat().includes(l.note));
    report.own = own;
    expect(own.map((l) => l.note), `the trig of step 11 is still its own note: ${JSON.stringify(own)}`).toEqual([60]);
    const eight = log.filter((l) => chords[2]!.includes(l.note)).map((l) => l.block);
    expect(own[0]!.block - Math.min(...eight), 'and plays a step after the 8-note chord').toBeGreaterThan(STEP / 2);
    record(kit.artifacts, 'voice-pool-rec-chord', report);
    console.log(`VPREC ${JSON.stringify(report)}`);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('rec chord');
  },
  900_000,
);

test(
  'DT2 1.17 live recording of a chord over four notes: every note of the trig has the chord\'s length; quantised recording puts the chord on its grid line',
  async () => {
    const rt = await loadSines('rec-chord-len');
    await setVoices(rt, 0, 16);
    await setAmp(rt, 8, 1); // ADSR, REL 8: a note ends 50 ms after its length
    const STEP = (1500 * 60) / 120 / 4; // blocks per step at 120 BPM
    const STEP_FRAMES = 32 * STEP;
    // two 6-note chords, one trig each. A held 3 steps (live), B held about 1.5 steps (quantised, played 6/24 late)
    const a = [47, 51, 55, 59, 63, 67]; // (not 60: the step-0 trig's note)
    const b = [49, 53, 57, 61, 65, 69];
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 1', { until: { ms: 30, why: 'a trig on step 0: the grid reference' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const chord = async (notes: number[], holdMs: number) => {
      await sendMidi(rt, notes.flatMap((n) => [0x90, n, 100]));
      await rt.ui.wait({ ms: holdMs, why: 'the chord is held' });
      await sendMidi(rt, notes.flatMap((n) => [0x80, n, 0]));
    };
    await rt.ui.tap('PLAY', { until: { ms: 30, why: 'live recording starts' }, held: 'RECORD' });
    await rt.ui.wait({ ms: 179, why: 'the grid line of step 2 (as the chord test)' });
    await chord(a, 375);
    await rt.ui.wait({ ms: 400, why: 'on' });
    await rt.ui.tap('STOP', { until: { ms: 600, why: 'stopped, the tails' } });
    // quantised live recording: RECORD held, PLAY twice
    await rt.ui.tap('PLAY', { until: { ms: 30, why: 'live recording starts' }, held: 'RECORD' });
    await rt.ui.tap('PLAY', { until: { ms: 30, why: 'quantised' }, held: 'RECORD' });
    await rt.ui.wait({ ms: 179 + 4 * 125 + 31 - 30, why: 'about 6/24 step after a grid line' });
    await chord(b, 190);
    await rt.ui.wait({ ms: 400, why: 'on' });
    await rt.ui.tap('STOP', { until: { ms: 600, why: 'stopped, the tails' } });
    await rt.ui.tap('STOP', { until: { ms: 100, why: 'stopped' } });

    // playback: each slot's gate (vp_gate) read against the PCM tap's sample count, about every emulated ms: a note's length is its gate
    const n0 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const frames = async () => Math.floor(((await rpc(rt.session, 'pcm.tap', { action: 'report' })) as { samples: number }).samples / 2);
    const t0 = await frames();
    const open = new Map<number, number>();
    const gates: { slot: number; on: number; off: number }[] = [];
    await rt.ui.tap('PLAY', { until: { ms: 1, why: 'playback' } });
    for (let t = 0; t < 1.4 * RATE; t = (await frames()) - t0) {
      const g = await bytes(rt, planSymbol(kit.plan, 'vp_gate'), 16);
      g.forEach((v, k) => {
        if (v && !open.has(k)) open.set(k, t);
        if (!v && open.has(k)) {
          gates.push({ slot: k, on: open.get(k)!, off: t });
          open.delete(k);
        }
      });
      await rt.ui.wait({ ms: 1, why: 'the next read of the gates' });
    }
    await rt.ui.tap('STOP', { until: { ms: 600, why: 'the tails' } });
    const n1 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
    const log = (await pool(rt)).log.slice(-(n1 - n0)).filter((l) => l.track === 0);
    const ref = log.find((l) => l.note === 60)!; // the step-0 trig
    /** The gate of a logged note start: the first interval of its slot that opens after the previous start on that slot. */
    const len = (l: (typeof log)[number]) => {
      const before = log.filter((m) => m.slot === l.slot && m.block < l.block).length;
      const g = gates.filter((v) => v.slot === l.slot)[before];
      return g ? (g.off - g.on) / STEP_FRAMES : -1;
    };
    const report: Record<string, unknown> = {};
    for (const [name, notes] of [['live', a], ['quantised', b]] as const) {
      const got = log.filter((l) => notes.includes(l.note));
      const first = Math.min(...got.map((l) => l.block));
      const main = got.filter((l) => l.block === first);
      const side = got.filter((l) => l.block !== first);
      const r = {
        main: main.map((l) => [l.note, len(l)]),
        side: side.map((l) => [l.note, l.block - first, len(l)]),
        grid: (first - ref.block) / STEP,
      };
      report[name] = r;
      const why = JSON.stringify(r);
      expect(main.length, `${name}: the six notes on the chord's trig: ${why}`).toBe(6);
      expect(side.length, `${name}: none elsewhere: ${why}`).toBe(0);
      const mainLen = len(main[0]!);
      expect(mainLen, `${name}: the chord's notes have a length (gate measured): ${why}`).toBeGreaterThan(0.5);
      for (const l of main) expect(Math.abs(len(l) - mainLen), `${name}: every note of the chord has the chord's length: ${why}`).toBeLessThan(0.1);
    }
    const q = report.quantised as { grid: number };
    // (played about 6/24 step off a grid line: measured on step 7's; unquantised it would sit that far off it)
    expect(Math.abs(q.grid - Math.round(q.grid)) * STEP, `quantised: the chord on a grid line: ${JSON.stringify(q)}`).toBeLessThan(2);
    record(kit.artifacts, 'voice-pool-rec-chord-len', report);
    console.log(`VPRECLEN ${JSON.stringify(report)}`);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('rec chord len');
  },
  900_000,
);

test(
  'DT2 1.17 note starts: a sequencer trig, a MIDI note, the track key and a KEYBOARD key start alike (the same samples, the same delay from the block of the note-on) at VOICES 1 and 4',
  async () => {
    const rt = await loadSines('onset');
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    await setAmp(rt, 8, 1); // ADSR, REL 8: a note ends 50 ms after its key
    const key = async (k: string, down: boolean, ms: number) => {
      await rt.session.client.inputButton(button(k), down);
      await rt.ui.wait({ ms, why: 'a key' });
    };
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 1', { until: { ms: 30, why: 'a trig on step 0' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const report: Record<string, unknown> = {};
    for (const voices of [1, 4]) {
      await setVoices(rt, 0, voices);
      const n0 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
      const x = await capture(rt, `onset-${voices}`, async () => {
        await rt.ui.wait({ ms: 50, why: 'silence' });
        await rt.ui.tap('PLAY', { until: { ms: 100, why: 'the trig of step 0' } });
        await rt.ui.tap('STOP', { until: { ms: 500, why: 'stopped' } });
        await sendNote(rt, 1, 60, 100);
        await rt.ui.wait({ ms: 100, why: 'the note' });
        await sendNoteOff(rt, 1, 60);
        await rt.ui.wait({ ms: 500, why: 'the tail' });
        await key('TRIG 1', true, 100);
        await key('TRIG 1', false, 500);
        await rt.ui.tap('KEYBOARD', { until: { ms: 200, why: 'the keyboard view' } });
        await key('TRIG 9', true, 100);
        await key('TRIG 9', false, 500);
        await rt.ui.tap('KEYBOARD', { until: { ms: 200, why: 'the step view' } });
      });
      const n1 = await u32(rt, planSymbol(kit.plan, 'vp_log_n'));
      const log = (await pool(rt)).log.slice(-(n1 - n0)).filter((l) => l.track === 0);
      const on: number[] = []; // where the output leaves 100 ms of silence
      let quiet = 4800;
      for (let i = 0; i < x.length; i++) {
        if (Math.abs(x[i]!) > 2e-5) {
          if (quiet >= 4800) on.push(i);
          quiet = 0;
        } else quiet++;
      }
      const heads = on.map((i) => Array.from(x.slice(i, i + 96)));
      const delay = on.map((o, i) => o - 32 * (log[i]?.block ?? 0));
      const diff = heads.map((h) => Math.max(...h.map((v, i) => Math.abs(v - heads[0]![i]!))));
      const r = { on, starts: log.map((l) => [l.block, l.slot, l.how]), delay: delay.map((d) => d - delay[0]!), diff, peak: Math.max(...heads[0]!.map(Math.abs)) };
      report[`voices${voices}`] = r;
      const why = JSON.stringify(r);
      expect(on.length, `VOICES ${voices}: four notes sound: ${why}`).toBe(4);
      expect(log.length, `VOICES ${voices}: four note starts: ${why}`).toBe(4);
      expect(r.delay, `VOICES ${voices}: every note sounds the same number of samples after its block: ${why}`).toEqual([0, 0, 0, 0]);
      for (const d of diff) expect(d, `VOICES ${voices}: the first 96 samples are the sequencer trig's: ${why}`).toBeLessThan(r.peak * 0.01);
    }
    record(kit.artifacts, 'voice-pool-onset', report);
    console.log(`VPONSET ${JSON.stringify(report)}`);
    await setVoices(rt, 0, 1);
    await rt.session.expectNoFault('onset');
  },
  900_000,
);
