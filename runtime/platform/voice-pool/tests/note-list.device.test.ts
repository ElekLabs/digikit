import { expect, test } from 'vitest';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { sendCc, sendMidi } from '@digi/regression/runtime/midi.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-kit.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import { HZ, RATE, bytes, hzOf, poke, tone, u32, voiceRig } from './rig.ts';

/**
 * Note lists (DT2 1.17, out/runs/note-list): the pattern's note pool (8192 six-byte entries {track, step, note, velocity, length, micro}, a linked
 * list per step). Device test because only the firmware shows it: the pool, its loader and the recorder are the stock firmware's, the notes are played
 * by the block interrupt. Track 1 plays a 440 Hz sine (note 60), so a note's level and length are read from its own frequency in the PCM tap.
 */

const kit = cardRig('dt2', 'note-list', {
  devices: ['dt2'],
  dsp: 'sharc',
  roots: rootsOf('voice-pool'),
  project: true,
  uploads: true,
  relaxFs: true,
  initial: () => ({ selection: [] }),
  storeExtra: [cardStore('dt2').setB],
});
const vr = voiceRig(kit);

const PATTERNS = 0x41776cb8; // project object + 0x1c (finding 121)
const PATTERN_SIZE = 0x1db8c;
const POOL = 0x6a50; // the note pool in a pattern
const PATTERN_ON = 0x44f370a0; // *(*it + 0x138): the pattern that is on
const LEN_TABLE = 0x401f07a8; // a length's counter at [len + 1]
const STEP_MS = 125; // 120 BPM
const STEP2_MS = 30 + 179; // from the PLAY tap to the grid line of step 2 (measured, voice-pool.device.test.ts)

type Entry = { i: number; note: number; vel: number; len: number; micro: number };

async function patternBase(rt: Rt): Promise<number> {
  const idx = await u32(rt, (await u32(rt, PATTERN_ON)) + 0x138);
  return PATTERNS + idx * PATTERN_SIZE;
}
async function poolBase(rt: Rt): Promise<number> {
  return (await patternBase(rt)) + POOL;
}
async function s16(rt: Rt, addr: number): Promise<number> {
  const w = await u32(rt, addr & ~3);
  const h = addr & 2 ? w & 0xffff : w >>> 16;
  return h >= 0x8000 ? h - 0x10000 : h;
}
/** The list of (track, step) in the pattern that is on. */
async function list(rt: Rt, t: number, s: number): Promise<Entry[]> {
  const pool = await poolBase(rt);
  const out: Entry[] = [];
  let i = await s16(rt, pool + 0xc000 + 2 * (128 * t + s));
  while (i >= 0 && out.length < 64) {
    const a = pool + 6 * i;
    const b = await bytes(rt, a & ~3, 12);
    const e = b.slice(a & 3, (a & 3) + 6);
    out.push({ i, note: e[2]!, vel: e[3]!, len: e[4]!, micro: e[5]! });
    i = await s16(rt, pool + 0xd000 + 2 * i);
  }
  return out;
}
/** The notes of a list as absolute notes (element 0 absolute, the others 0x40 + semitones from it), padding left out. */
function notesOf(l: Entry[]): { note: number; vel: number; len: number }[] {
  if (!l.length || l[0]!.note === 0xff) return [];
  return l.filter((e, k) => k === 0 || e.note !== 0xff).map((e, k) => ({ note: k === 0 ? e.note : l[0]!.note + e.note - 0x40, vel: e.vel, len: e.len }));
}
/** Free entries of the pool (bit set = free). */
async function freeEntries(rt: Rt, max = 8192): Promise<number[]> {
  const pool = await poolBase(rt);
  const free: number[] = [];
  for (let w = 0; w < 256 && free.length < max; w++) {
    const v = await u32(rt, pool + 0x11000 + 4 * w);
    for (let b = 0; b < 32 && free.length < max; b++) if ((v >>> b) & 1) free.push(32 * w + b);
  }
  return free;
}
async function setEntry(rt: Rt, i: number, e: number[]) {
  const a = (await poolBase(rt)) + 6 * i;
  const al = a & ~3;
  const cur = await bytes(rt, al, 12);
  e.forEach((v, j) => (cur[a - al + j] = v));
  await poke(rt, al, cur);
}
/** Poke a list onto (t, s) that holds a trig: its entries are reused, more are taken from the free ones (as the stock writer links them). */
async function pokeList(rt: Rt, t: number, s: number, elems: number[][]) {
  const pool = await poolBase(rt);
  const old = await list(rt, t, s);
  const idx = [...old.map((x) => x.i)];
  const more = elems.length - idx.length;
  if (more > 0) idx.push(...(await freeEntries(rt, more)));
  for (let k = 0; k < elems.length; k++) {
    await setEntry(rt, idx[k]!, [t, s, ...elems[k]!]);
    const nx = k === elems.length - 1 ? -1 : idx[k + 1]!;
    await poke(rt, pool + 0xd000 + 2 * idx[k]!, [(nx >> 8) & 0xff, nx & 0xff]);
    if (k >= old.length) {
      const wa = pool + 0x11000 + 4 * (idx[k]! >> 5);
      const v = (await u32(rt, wa)) & ~(1 << (idx[k]! & 31));
      await poke(rt, wa, [(v >>> 24) & 0xff, (v >>> 16) & 0xff, (v >>> 8) & 0xff, v & 0xff]);
    }
  }
}
async function table(rt: Rt, len: number): Promise<number> {
  return u32(rt, LEN_TABLE + 4 * (len + 1));
}
/** AMP REL (CC 83) and the AMP envelope mode (CC 87: 0 AHD, 1 ADSR) of track 1 over its MIDI channel. */
async function setAmp(rt: Rt, rel: number, mode: number) {
  await sendCc(rt, 1, 83, rel);
  await sendCc(rt, 1, 87, mode ? 127 : 0);
  await rt.ui.wait({ ms: 200, why: 'the smoothed value reaches the frame' });
}
/** Notes held together (one USB transfer), let go together. */
async function chord(rt: Rt, ns: number[], vel: number, holdMs: number) {
  await sendMidi(rt, ns.flatMap((n) => [0x90, n, vel]));
  await rt.ui.wait({ ms: holdMs, why: 'the notes are held' });
  await sendMidi(rt, ns.flatMap((n) => [0x80, n, 0]));
}
/** One pass of live recording from step 0: `plays` at their times (ms after PLAY), then STOP. */
async function recordPass(rt: Rt, plays: { at: number; notes: number[]; vel: number; hold: number }[], total = 2000) {
  await rt.ui.tap('PLAY', { until: { ms: 30, why: 'live recording starts' }, held: 'RECORD' });
  let now = 30;
  for (const p of plays) {
    await rt.ui.wait({ ms: p.at - now, why: 'the step of the notes' });
    await chord(rt, p.notes, p.vel, p.hold);
    now = p.at + p.hold;
  }
  if (total > now) await rt.ui.wait({ ms: total - now, why: 'the rest of the pass' });
  await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped, the tails' } });
}
/** The amplitude envelope of `hz` in hops of 5 ms (50 ms windows). */
function envelope(x: Float32Array, hz: number, from = 0, to = x.length, win = 2400, hop = 240): number[] {
  const out: number[] = [];
  for (let i = from; i + win <= to; i += hop) out.push(tone(x, hz, i, i + win));
  return out;
}
/** The time a tone sounds in [from, to): hops at or above half its peak there, in ms; and its peak. */
function sounding(x: Float32Array, hz: number, from: number, to: number): { ms: number; peak: number } {
  const env = envelope(x, hz, from, to);
  const peak = Math.max(...env);
  return { ms: env.filter((v) => v >= peak / 2).length * 5, peak };
}

test(
  'DT2 1.17 note pool facts (stage 0): where the pool is, a stock trig is four entries, the loader keeps longer lists sorted by signed micro, entry 0 velocity and length with 0xff = the track',
  async () => {
    const rt = await vr.loadSines('facts');
    const report: Record<string, unknown> = {};
    // a recorded chord at VOICES 1 (the stock recorder, an audio track): each note replaces the last, the trig is NOT1 and three padding entries
    await recordPass(rt, [{ at: STEP2_MS, notes: [60, 64, 67], vel: 100, hold: 300 }]);
    const rec = await list(rt, 0, 2);
    report.recorded = rec;
    expect(rec.map((e) => [e.note, e.vel]), 'the last note as NOT1, padded with 0xff to four entries, one velocity').toEqual([[67, 100], [0xff, 100], [0xff, 100], [0xff, 100]]);
    expect(new Set(rec.map((e) => e.len)).size, 'one length on every entry').toBe(1);
    // stock overdub on an audio track replaces the trig's notes
    await recordPass(rt, [{ at: STEP2_MS, notes: [48], vel: 60, hold: 300 }]);
    report.stockOverdub = await list(rt, 0, 2);
    expect(notesOf(await list(rt, 0, 2)).map((n) => n.note), 'VOICES 1: the stock recorder replaces').toEqual([48]);
    // a 16-entry list on step 8 (vel 40, len 10 on entry 0; entry 9 micro -3), and a trig on step 12 whose velocity and length are 0xff
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 9', { until: { ms: 30, why: 'a trig on step 8' } });
    await rt.ui.tap('TRIG 13', { until: { ms: 30, why: 'a trig on step 12' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    expect((await list(rt, 0, 8)).length, 'a grid trig is four entries').toBe(4);
    const sixteen = Array.from({ length: 16 }, (_, k) => (k === 0 ? [48, 40, 10, 0] : [0x40 + k, 10 + 7 * k, 5 + 3 * k, k === 9 ? 0xfd : 0]));
    await pokeList(rt, 0, 8, sixteen);
    await pokeList(rt, 0, 12, [[60, 0xff, 0xff, 0], [0xff, 0xff, 0xff, 0], [0xff, 0xff, 0xff, 0], [0xff, 0xff, 0xff, 0]]);
    expect((await list(rt, 0, 8)).map((e) => [e.note, e.vel, e.len, e.micro]), 'the poked list').toEqual(sixteen);
    // the block interrupt's read of entry 0: probe after it stored the amp counter
    await rt.session.client.pcProbeSet({ keep: 16, probes: [{ pc: 0x4002e43e, label: 'isr_len', words: [0x80004684, 0x800047dc] }] });
    await rt.ui.tap('PLAY', { until: { ms: 2050, why: 'one round' } });
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    const hits = (await rt.session.client.pcProbeReport()).probes[0]!.hits.map((h) => h.words.map((w) => Number(w)));
    await rt.session.client.pcProbeClear();
    const pat = await patternBase(rt);
    const trackVel = (await bytes(rt, pat + 0x480, 4))[0]!;
    const trackLen = (await bytes(rt, pat + 0x480, 4))[1]!;
    const want = [
      [await table(rt, 50), 60 << 24], // step 2: the bass as recorded (vel 60 len 50 or near)
      [await table(rt, 10), 40 << 24], // step 8: entry 0 vel 40 len 10
      [await table(rt, trackLen), trackVel << 24], // step 12: 0xff = the track's
    ];
    report.isr = { hits, trackVel, trackLen, want };
    expect(hits.length, 'three trigs play').toBe(3);
    expect(hits[1], 'entry 0 velocity 40 << 8 and the counter of length 10').toEqual(want[1]);
    expect(hits[2], "velocity and length 0xff: the track's").toEqual(want[2]);
    expect(hits[0]![1], 'the recorded velocity').toBe(want[0]![1]);
    // save and load the project: the 16 entries come back, sorted by micro as signed: entry 9 (-3) first
    await savePanelProject(rt);
    await loadPanelProject(rt);
    const back = await list(rt, 0, 8);
    report.reloaded = back;
    expect(back.length, 'the loader keeps all 16 entries').toBe(16);
    expect(back.map((e) => [e.note, e.vel, e.len, e.micro]), 'sorted by micro (signed): micro -3 first, then the others in order').toEqual([sixteen[9], ...sixteen.filter((_, k) => k !== 9)]);
    record(kit.artifacts, 'note-list-facts', report);
    console.log(`NLFACTS ${JSON.stringify(report)}`);
    await rt.session.expectNoFault('note pool facts');
  },
  900_000,
);
