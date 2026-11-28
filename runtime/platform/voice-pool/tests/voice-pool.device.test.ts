import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, test } from 'vitest';
import type { DkSession } from '@digi/dk-session';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, repoRoot } from '@digi/test-support';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { encodeSettings } from '@digi/regression/runtime/project-kit.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { dspBytes } from '@digi/regression/runtime/dsp-state.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import type { TestRuntime } from '@digi/regression/support.ts';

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
    log,
  };
}
async function stats(rt: Rt): Promise<number[]> {
  const s = planSymbol(kit.plan, 'vp_stats');
  return [await u32(rt, s), await u32(rt, s + 4), await u32(rt, s + 8), await u32(rt, s + 12)];
}

async function setVoices(rt: Rt, track: number, n: number) {
  await rt.session.client.call('mem.cf.write', { addr: planSymbol(kit.plan, 'vp_voices') + track, hex: n.toString(16).padStart(2, '0') });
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

test(
  'DT2 1.17 voice pool: stock mono at VOICES 1, chords, stealing order, the borrowed track plays, no stuck notes, faded steals, DSP cost',
  async () => {
    const spec = { modules: ['test/stock-pool'], selection: [kit.mod('test/stock-pool').name] };
    const rt = (await kit.load('pool', spec)) as TestRuntime & Rt;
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

    // 3. VOICES 16: 16 held notes take every slot; track 2's note then steals the oldest (faded), track 1's next note the next oldest.
    await setVoices(rt, 0, 16);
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
  'DT2 1.17 DIGIKIT > VOICES: the saved key voice/count gives the module its counts at the boot',
  async () => {
    const counts = Buffer.from([4, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 16]);
    const saved = encodeSettings(1, [['voice/count', counts]]);
    const sector = Buffer.concat([saved, Buffer.alloc(512 - (saved.length % 512 || 512))]);
    const rt = (await kit.load('saved', { selection: [], foreign: { [cardStore('dt2').setA]: sector } })) as TestRuntime & Rt;
    const got = await bytes(rt, planSymbol(kit.plan, 'vp_voices'), 16);
    expect(got, 'the saved counts are in the module after the boot (the boot builds the SETTINGS list)').toEqual([...counts]);
    await rt.session.expectNoFault('saved VOICES');
  },
  900_000,
);
