import { expect, test } from 'vitest';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { sendCc, sendMidi } from '@digi/regression/runtime/midi.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-kit.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import { button, encoder } from '@digi/test-support';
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
  const idx = old.map((x) => x.i);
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

test(
  'DT2 1.17 note lists: a bass overdubbed under a recorded chord keeps the chord, with its own velocity and its own length, held longer or shorter than the chord',
  async () => {
    const rt = await vr.loadSines('overdub');
    await vr.setVoices(rt, 0, 8);
    await setAmp(rt, 8, 1); // ADSR, REL 8: a note ends about 50 ms after its length
    const report: Record<string, unknown> = {};
    // pass 1: C-E-G (vel 100) on step 2 held 4 steps, on step 10 held 1 step; pass 2: a bass C2 (vel 50) on step 2 held 1 step, on step 10 held 5 steps
    const s10 = STEP2_MS + 8 * STEP_MS;
    await recordPass(rt, [
      { at: STEP2_MS, notes: [60, 64, 67], vel: 100, hold: 4 * STEP_MS },
      { at: s10, notes: [60, 64, 67], vel: 100, hold: STEP_MS },
    ]);
    await recordPass(rt, [
      { at: STEP2_MS, notes: [48], vel: 50, hold: STEP_MS },
      { at: s10, notes: [48], vel: 50, hold: 5 * STEP_MS },
    ]);
    const l2 = notesOf(await list(rt, 0, 2));
    const l10 = notesOf(await list(rt, 0, 10));
    report.lists = { l2, l10, raw2: await list(rt, 0, 2) };
    for (const [name, l, bassLonger] of [['step 2', l2, false], ['step 10', l10, true]] as const) {
      const why = JSON.stringify(l);
      expect(l.map((n) => n.note).sort((a, b) => a - b), `${name}: the chord stays, the bass is added: ${why}`).toEqual([48, 60, 64, 67]);
      const bass = l.find((n) => n.note === 48)!;
      const ch = l.filter((n) => n.note !== 48);
      for (const n of ch) expect(n.vel, `${name}: the chord's velocity: ${why}`).toBe(100);
      expect(bass.vel, `${name}: the bass's own velocity: ${why}`).toBe(50);
      expect(new Set(ch.map((n) => n.len)).size, `${name}: the chord's notes one length: ${why}`).toBe(1);
      if (bassLonger) expect(bass.len, `${name}: the bass held longer has the longer length: ${why}`).toBeGreaterThan(ch[0]!.len);
      else expect(bass.len, `${name}: the bass held shorter has the shorter length: ${why}`).toBeLessThan(ch[0]!.len);
    }
    // playback: every note sounds, the bass at its own level and for its own length
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const n0 = await u32(rt, vr.sym('vp_log_n'));
    const x = await vr.capture(rt, 'overdub', async () => {
      await rt.ui.tap('PLAY', { until: { ms: 2050, why: 'one round' } });
      await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped, the tails' } });
    });
    const n1 = await u32(rt, vr.sym('vp_log_n'));
    const log = (await vr.pool(rt)).log.slice(-(n1 - n0)).filter((l) => l.track === 0);
    report.log = log;
    expect(log.map((l) => l.note).sort((a, b) => a - b), 'eight notes start: the two chords and the two basses').toEqual([48, 48, 60, 60, 64, 64, 67, 67]);
    const blocks = [...new Set(log.map((l) => l.block))];
    expect(blocks.length, 'each trig starts its four notes in one block').toBe(2);
    // the capture starts with PLAY: step 2's trig at about 0.125 s * 2, step 10's at 1.25 s; windows that hold one trig each
    const half = Math.round(1.1 * RATE);
    const m: Record<string, { ms: number; peak: number }> = {};
    for (const [w, from, to] of [['2', 0, half], ['10', half, x.length]] as const)
      for (const n of [48, 60, 64, 67]) m[`${w}:${n}`] = sounding(x, hzOf(HZ.t1, n), from, to);
    report.measured = m;
    const why = JSON.stringify(m);
    // levels: velocity 50 against 100 is about 16 dB down on stock's 40 dB curve (voice-pool PARA_LOG2_VEL)
    for (const w of ['2', '10']) {
      const chordPeak = Math.min(m[`${w}:60`]!.peak, m[`${w}:64`]!.peak, m[`${w}:67`]!.peak);
      const ratio = m[`${w}:48`]!.peak / chordPeak;
      expect(ratio, `step ${w}: the bass at its own velocity, well below the chord: ${why}`).toBeLessThan(0.4);
      expect(ratio, `step ${w}: but it sounds: ${why}`).toBeGreaterThan(0.05);
    }
    // lengths: step 2's bass shorter than its chord, step 10's longer
    expect(m['2:48']!.ms, `step 2: the bass ends before the chord: ${why}`).toBeLessThan(m['2:60']!.ms - 150);
    expect(m['10:48']!.ms, `step 10: the bass sounds on after the chord: ${why}`).toBeGreaterThan(m['10:60']!.ms + 200);
    report.stats = await bytes(rt, vr.sym('vp_nl_stats'), 16);
    record(kit.artifacts, 'note-list-overdub', report);
    console.log(`NLOVERDUB ${JSON.stringify(report)}`);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('overdub');
  },
  900_000,
);

test(
  'DT2 1.17 note lists: while a live-recorded bass is held on a pool track, the recorded chords under it keep playing; the bass ends at its release with its own length',
  async () => {
    const rt = await vr.loadSines('held-play');
    await vr.setVoices(rt, 0, 8);
    await setAmp(rt, 8, 1); // ADSR, REL 8: a note ends about 50 ms after its gate
    const report: Record<string, unknown> = {};
    const s6 = STEP2_MS + 4 * STEP_MS;
    const CH = [60, 64, 67];
    // pass 1: the chord on step 2 and on step 6, held a step each
    await recordPass(rt, [
      { at: STEP2_MS, notes: CH, vel: 100, hold: STEP_MS },
      { at: s6, notes: CH, vel: 100, hold: STEP_MS },
    ]);
    const before2 = notesOf(await list(rt, 0, 2));
    const before6 = notesOf(await list(rt, 0, 6));
    expect(before2.map((n) => n.note), 'the chord on step 2').toEqual(CH);
    expect(before6.map((n) => n.note), 'the chord on step 6').toEqual(CH);
    // pass 2, captured: a bass key held from step 2 over step 6 (six steps) while the chords play
    const HOLD = 6 * STEP_MS;
    const n0 = await u32(rt, vr.sym('vp_log_n'));
    const u0 = await u32(rt, vr.sym('vp_under_n'));
    const x = await vr.capture(rt, 'held-play', () => recordPass(rt, [{ at: STEP2_MS + 10, notes: [48], vel: 60, hold: HOLD }]));
    // the sequencer's trigs on the track while the key holds it: the stock gate drops them (cf.voice.site.seq_gate), the pool lets them under
    report.under = (await u32(rt, vr.sym('vp_under_n'))) - u0;
    const n1 = await u32(rt, vr.sym('vp_log_n'));
    report.log = (await vr.pool(rt)).log.slice(-(n1 - n0)).filter((l) => l.track === 0);
    // the reference: the same pattern played back (now with the bass on step 2)
    const y = await vr.capture(rt, 'held-ref', async () => {
      await rt.ui.tap('PLAY', { until: { ms: 2050, why: 'one round' } });
      await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped, the tails' } });
    });
    await rt.ui.wait({ ms: 200, why: 'the releases' });
    const gates = (await vr.pool(rt)).gate;
    // the chord tones in a window after each trig: held (x) against played back (y); both captures start at the PLAY tap
    const win = (ms: number) => [Math.round((ms / 1000) * RATE), Math.round(((ms + 200) / 1000) * RATE)] as const;
    const lv: Record<string, number[]> = {};
    for (const [w, at] of [['2', STEP2_MS + 40], ['6', s6 + 20]] as const)
      for (const n of [64, 67]) {
        const [a, b] = win(at);
        lv[`${w}:${n}`] = [tone(x, hzOf(HZ.t1, n), a, b), tone(y, hzOf(HZ.t1, n), a, b)];
      }
    const bassHeld = sounding(x, hzOf(HZ.t1, 48), 0, x.length);
    const bassPlayed = sounding(y, hzOf(HZ.t1, 48), 0, y.length);
    const after2 = notesOf(await list(rt, 0, 2));
    const after6 = notesOf(await list(rt, 0, 6));
    Object.assign(report, { lv, bassHeld, bassPlayed, after2, after6, gates });
    console.log(`NLHELD ${JSON.stringify(report)}`);
    record(kit.artifacts, 'note-list-held-play', report);
    const why = JSON.stringify(lv);
    expect(report.under, 'one note-on went under the held bass: the step-6 chord (the step-2 chord started before the key)').toBe(1);
    for (const [k, [held, ref]] of Object.entries(lv)) expect(held, `chord tone ${k} sounds under the held bass as on playback: ${why}`).toBeGreaterThan(0.5 * ref!);
    // the bass: its gate is the key (about HOLD), stored with its own length and velocity next to the chord's
    expect(Math.abs(bassHeld.ms - HOLD), `the held bass ends at its release: ${JSON.stringify(bassHeld)}`).toBeLessThan(200);
    expect(Math.abs(bassPlayed.ms - HOLD), `played back with its own length: ${JSON.stringify(bassPlayed)}`).toBeLessThan(250);
    const bass = after2.find((n) => n.note === 48);
    expect(bass?.vel, `the bass stored on step 2 with its velocity: ${JSON.stringify(after2)}`).toBe(60);
    expect(after2.filter((n) => n.note !== 48), 'the chord on step 2 as recorded').toEqual(before2);
    expect(bass!.len, 'the bass longer than the chord').toBeGreaterThan(before2[0]!.len);
    expect(after6, 'the chord on step 6 as recorded').toEqual(before6);
    expect(gates.filter((g) => g).length, `nothing sounds on after STOP: ${JSON.stringify(gates)}`).toBe(0);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('held play');
  },
  900_000,
);

test(
  'DT2 1.17 note lists: a live key and a sequencer note of the same pitch on a pool track each end at their own release, in either order',
  async () => {
    const rt = await vr.loadSines('same-pitch');
    await vr.setVoices(rt, 0, 8);
    await setAmp(rt, 8, 1);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 3', { until: { ms: 30, why: 'a trig on step 2' } });
    await rt.ui.tap('TRIG 5', { until: { ms: 30, why: 'a trig on step 4' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const pad = [0xff, 100, 4, 0];
    const gated = async () => (await vr.pool(rt)).gate.filter((g) => g).length;
    const report: Record<string, unknown> = {};
    // a: the sequencer's C (length 55, about 750 ms) on step 2, the key C pressed after it, step 4's E passes under the key, the key let go
    // before the sequencer's C ends: the key's note ends, the sequencer's C sounds on to its length
    await pokeList(rt, 0, 2, [[60, 100, 55, 0], pad, pad, pad]);
    await pokeList(rt, 0, 4, [[64, 100, 4, 0], pad, pad, pad]);
    await rt.ui.tap('PLAY', { until: { ms: STEP2_MS + STEP_MS - 30, why: 'step 2 plays' } });
    await sendMidi(rt, [0x90, 60, 100]);
    await rt.ui.wait({ ms: 2 * STEP_MS, why: 'the key held over step 4' });
    await sendMidi(rt, [0x80, 60, 0]);
    await rt.ui.wait({ ms: 120, why: 'the key let go' });
    const aMid = await gated();
    await rt.ui.wait({ ms: 900, why: 'the sequencer C ends' });
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    await rt.ui.wait({ ms: 200, why: 'the releases' });
    const aEnd = (await vr.pool(rt)).gate;
    // b: the key C held from before step 2, the sequencer's short C (length 4) passes under it and ends: the key's note sounds on to its release
    await pokeList(rt, 0, 2, [[60, 100, 4, 0], pad, pad, pad]);
    await rt.ui.tap('PLAY', { until: { ms: STEP2_MS - 60, why: 'before step 2' } });
    await sendMidi(rt, [0x90, 60, 100]);
    await rt.ui.wait({ ms: 4 * STEP_MS, why: 'the sequencer C passes under the key and ends' });
    const bMid = await gated();
    await sendMidi(rt, [0x80, 60, 0]);
    await rt.ui.wait({ ms: 300, why: 'the key let go' });
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    await rt.ui.wait({ ms: 200, why: 'the releases' });
    const bEnd = (await vr.pool(rt)).gate;
    Object.assign(report, { aMid, aEnd, bMid, bEnd, under: await u32(rt, vr.sym('vp_under_n')) });
    console.log(`NLSAME ${JSON.stringify(report)}`);
    record(kit.artifacts, 'note-list-same-pitch', report);
    expect(aMid, `a: after the key's release only the sequencer's C is held: ${JSON.stringify(report)}`).toBe(1);
    expect(aEnd.filter((g) => g).length, `a: no gate left open: ${JSON.stringify(report)}`).toBe(0);
    expect(bMid, `b: the key's C is held after the sequencer's C ended: ${JSON.stringify(report)}`).toBe(1);
    expect(bEnd.filter((g) => g).length, `b: no gate left open: ${JSON.stringify(report)}`).toBe(0);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('same pitch');
  },
  900_000,
);

/** Hold `trig` (in GRID RECORDING), then FUNC + `key`, let go. */
async function trigFunc(rt: Rt, trig: string, key: string) {
  await rt.session.client.inputButton(button(trig), true);
  await rt.ui.wait({ ms: 60, why: 'the trig is held' });
  await rt.ui.tap(key, { until: { ms: 150, why: 'the command' }, held: 'FUNC' });
  await rt.session.client.inputButton(button(trig), false);
  await rt.ui.wait({ ms: 100, why: 'let go' });
}
test(
  'DT2 1.17 note lists of 16: a held 16-note chord records as one trig and plays as one; the stock NOTn setter, save and load, pattern reload, trig and pattern copy and paste and a cleared trig keep or remove the whole list; a full pool drops the new note',
  async () => {
    const rt = await vr.loadSines('sixteen');
    await vr.setVoices(rt, 0, 16);
    const report: Record<string, unknown> = {};
    const chord16 = Array.from({ length: 16 }, (_, i) => 48 + i);
    // 1. a 16-note chord held over step 2 (one USB transfer): one trig of 16 notes, every entry with entry 0's micro
    await rt.session.client.pcProbeSet({ keep: 64, probes: [
      { pc: 0x400392be, label: 'write', stack: 5 },
      { pc: 0x401ad19e, label: 'resize', stack: 4 },
      { pc: 0x4005937c, label: 'reset', stack: 3 },
      { pc: vr.sym('vp_rec_note'), label: 'vp_rec', stack: 8 },
      { pc: vr.sym('vp_not_resize'), label: 'vp_resize', stack: 4 },
    ] });
    await recordPass(rt, [{ at: STEP2_MS + 20, notes: chord16, vel: 90, hold: 200 }]);
    const l = await list(rt, 0, 2);
    report.recorded = l;
    const why = JSON.stringify({ l, stats: await bytes(rt, vr.sym('vp_nl_stats'), 16) });
    console.log(`NLDBG ${why} ${JSON.stringify(await rt.session.client.pcProbeReport())}`);
    await rt.session.client.pcProbeClear();
    expect(notesOf(l).map((n) => n.note).sort((a, b) => a - b), `the 16 notes on step 2: ${why}`).toEqual(chord16);
    expect(new Set(l.map((e) => e.micro)).size, `one micro on every entry: ${why}`).toBe(1);
    for (const s of [1, 3]) expect(notesOf(await list(rt, 0, s)), `no note spilled onto step ${s}`).toEqual([]);
    // a 17th note overdubbed (dropped: the trig is full) and held long: the 16 keep their own lengths (its release changes no other note)
    const lens = l.map((e) => e.len);
    await recordPass(rt, [{ at: STEP2_MS + 20, notes: [70], vel: 90, hold: 700 }]);
    const after17 = await list(rt, 0, 2);
    expect(after17.length, 'the 17th note is not added').toBe(16);
    expect(after17.map((e) => e.len), `a dropped note's release leaves the lengths: ${JSON.stringify(after17)}`).toEqual(lens);
    // 2. playback: 16 notes start in one block on 16 slots
    const n0 = await u32(rt, vr.sym('vp_log_n'));
    await rt.ui.tap('PLAY', { until: { ms: 600, why: 'step 2 plays' } });
    await rt.ui.tap('STOP', { until: { ms: 400, why: 'stopped' } });
    const n1 = await u32(rt, vr.sym('vp_log_n'));
    const log = (await vr.pool(rt)).log.slice(-(n1 - n0)).filter((x) => x.track === 0);
    report.played = log;
    expect(log.map((x) => x.note).sort((a, b) => a - b), `16 notes play: ${JSON.stringify(log)}`).toEqual(chord16);
    expect(new Set(log.map((x) => x.block)).size, 'in one block').toBe(1);
    expect(new Set(log.map((x) => x.slot)).size, 'on 16 slots').toBe(16);
    // 3. the stock NOTn setter on the 16-note trig: the same note as NOT1 again (vel 70) makes the stock recorder set NOT1 and NOT2..NOT4 (each
    // a resize of the list to four, cf.voice.hook.not_resize); the list stays 16 and NOT1 takes the new velocity
    const kept0 = await u32(rt, vr.sym('vp_nl_kept'));
    await recordPass(rt, [{ at: STEP2_MS + 20, notes: [48], vel: 70, hold: 60 }], 600);
    const noted = await list(rt, 0, 2);
    report.noted = { noted, kept: (await u32(rt, vr.sym('vp_nl_kept'))) - kept0 };
    expect(noted.length, `still 16 entries: ${JSON.stringify(noted)}`).toBe(16);
    expect(noted[0]!.vel, 'NOT1 took the new velocity').toBe(70);
    expect((await u32(rt, vr.sym('vp_nl_kept'))) - kept0, 'the stock setter resized the 16-entry list to four and the guard kept it').toBeGreaterThan(0);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    // 4. trig copy (hold the trig, FUNC + RECORD) and paste onto step 6 (FUNC + STOP)
    await trigFunc(rt, 'TRIG 3', 'RECORD');
    await trigFunc(rt, 'TRIG 7', 'STOP');
    const pasted = await list(rt, 0, 6);
    report.pasted = pasted;
    expect(pasted.map((e) => [e.note, e.vel, e.len, e.micro]), 'the pasted trig holds the whole list').toEqual(noted.map((e) => [e.note, e.vel, e.len, e.micro]));
    // 5. a cleared trig (tap it off) leaves no notes behind: placed again it is a fresh trig of four
    await rt.ui.tap('TRIG 7', { until: { ms: 300, why: 'the trig off' } });
    const cleared = await list(rt, 0, 6);
    expect(notesOf(cleared), `a cleared trig leaves no notes: ${JSON.stringify(cleared)}`).toEqual([]);
    expect(cleared.length, 'its list cut to four entries').toBeLessThanOrEqual(4);
    await rt.ui.tap('TRIG 7', { until: { ms: 300, why: 'a new trig' } });
    const fresh = await list(rt, 0, 6);
    report.fresh = { cleared, fresh };
    expect(notesOf(fresh).length, `a new trig on the cleared step holds no old note: ${JSON.stringify(fresh)}`).toBeLessThanOrEqual(1);
    expect(fresh.length, 'of four entries').toBe(4);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    // 6. save, then add a note (overdub) and reload the pattern (FUNC + NO): the saved 16 come back; load the project: the same
    await savePanelProject(rt);
    await rt.ui.tap('PAGE TRIG', { until: { ms: 100, why: 'the main screen' } });
    const saved = await list(rt, 0, 2);
    await vr.setVoices(rt, 0, 16);
    await rt.ui.tap('NO', { until: { ms: 600, why: 'pattern reload' }, held: 'FUNC' });
    expect((await list(rt, 0, 2)).map((e) => [e.note, e.vel, e.len, e.micro]), 'pattern reload keeps the 16').toEqual(saved.map((e) => [e.note, e.vel, e.len, e.micro]));
    await loadPanelProject(rt);
    expect((await list(rt, 0, 2)).map((e) => [e.note, e.vel, e.len, e.micro]), 'project load keeps the 16').toEqual(saved.map((e) => [e.note, e.vel, e.len, e.micro]));
    // 7. pattern copy (FUNC + RECORD) to A02 (FUNC + STOP there): A02's step 2 holds the 16
    await rt.ui.tap('RECORD', { until: { ms: 300, why: 'pattern copied' }, held: 'FUNC' });
    await rt.ui.tap('TRIG 2', { until: { ms: 300, why: 'A02' }, held: 'PTN' });
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'pattern pasted' }, held: 'FUNC' });
    report.patternOn = (await patternBase(rt)).toString(16);
    expect(await patternBase(rt), 'A02 is on').toBe(PATTERNS + PATTERN_SIZE);
    expect((await list(rt, 0, 2)).map((e) => [e.note, e.vel, e.len, e.micro]), 'the pasted pattern holds the 16').toEqual(saved.map((e) => [e.note, e.vel, e.len, e.micro]));
    // 8. a full pool: only two entries free; a held 7-note chord on step 10 records as a trig of four (stock), the next two notes take the two
    // free entries, the last is dropped; the lists stay whole
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 11', { until: { ms: 30, why: 'a trig on step 10' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const pool = await poolBase(rt);
    const keep = (await freeEntries(rt, 2)).slice(0, 2);
    const bitmap = await bytes(rt, pool + 0x11000, 0x400);
    const full = Array(0x400).fill(0);
    for (const i of keep) full[(i >> 5) * 4 + 3 - ((i & 31) >> 3)] |= 1 << (i & 7);
    await poke(rt, pool + 0x11000, full);
    const st0 = await bytes(rt, vr.sym('vp_nl_stats'), 16);
    await recordPass(rt, [{ at: STEP2_MS + 8 * STEP_MS, notes: [62, 63, 64, 65, 66, 67, 68], vel: 80, hold: 100 }]);
    const st1 = await bytes(rt, vr.sym('vp_nl_stats'), 16);
    const l10 = await list(rt, 0, 10);
    report.full = { l10, st0, st1, keep };
    expect(l10.length, `step 10: four entries and the two free ones: ${JSON.stringify(l10)}`).toBe(6);
    expect(l10.every((e) => e.micro === l10[0]!.micro), 'one micro').toBe(true);
    expect(notesOf(l10).length, 'six notes').toBe(6);
    expect(st1[11]! - st0[11]!, 'the pool-full drops are counted').toBeGreaterThan(0);
    expect((await list(rt, 0, 2)).length, 'step 2 still 16').toBe(16);
    // the bitmap back as it was, less the two entries now used
    for (const i of keep) bitmap[(i >> 5) * 4 + 3 - ((i & 31) >> 3)]! &= ~(1 << (i & 7));
    await poke(rt, pool + 0x11000, bitmap);
    record(kit.artifacts, 'note-list-sixteen', report);
    console.log(`NLSIXTEEN ${JSON.stringify(report)}`);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('sixteen');
  },
  1_200_000,
);

test(
  'DT2 1.17 note lists: a 16-note trig on a VOICES 4 track plays four notes and leaves another track\'s held note alone',
  async () => {
    const rt = await vr.loadSines('cap');
    await vr.setVoices(rt, 0, 4);
    await vr.setVoices(rt, 1, 4);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 3', { until: { ms: 30, why: 'a trig on step 2' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    await pokeList(rt, 0, 2, Array.from({ length: 16 }, (_, k) => (k === 0 ? [48, 100, 0x7f, 0] : [0x40 + k, 100, 0x7f, 0])));
    // track 2 holds a note (MIDI channel 2) on its own slot
    await sendMidi(rt, [0x91, 60, 100]);
    await rt.ui.wait({ ms: 100, why: "track 2's note sounds" });
    const before = await vr.pool(rt);
    const k2 = before.log.at(-1)!.slot;
    const s0 = await vr.stats(rt);
    const n0 = await u32(rt, vr.sym('vp_log_n'));
    await rt.ui.tap('PLAY', { until: { ms: 600, why: 'step 2 plays' } });
    const p = await vr.pool(rt);
    const n1 = await u32(rt, vr.sym('vp_log_n'));
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    await sendMidi(rt, [0x81, 60, 0]);
    const started = p.log.slice(-(n1 - n0)).filter((x) => x.track === 0);
    const s1 = await vr.stats(rt);
    const r = { started, k2, owner: p.owner, gate: p.gate, dropped: s1[3]! - s0[3]! };
    console.log(`NLCAP ${JSON.stringify(r)}`);
    expect(started.length, `four notes start: ${JSON.stringify(r)}`).toBe(4);
    expect(started.map((x) => x.slot), "none on track 2's slot").not.toContain(k2);
    expect(p.owner[k2], "track 2's slot is still track 2's").toBe(1);
    expect(p.gate[k2], 'and its note still held').toBe(1);
    expect(r.dropped, 'the other 12 are not played').toBe(12);
    await vr.setVoices(rt, 0, 1);
    await vr.setVoices(rt, 1, 1);
    await rt.session.expectNoFault('voices cap');
  },
  600_000,
);

test(
  'DT2 1.17 note lists: the TRIG page NOTE knob on a held 6-note trig moves NOT1 and keeps all six notes (the relative NOTE edit resized the list to four)',
  async () => {
    const rt = await vr.loadSines('note-knob');
    await vr.setVoices(rt, 0, 8);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 3', { until: { ms: 30, why: 'a trig on step 2' } });
    const six = [
      [48, 100, 20, 0],
      [0x44, 90, 20, 0],
      [0x47, 80, 20, 0],
      [0x4c, 70, 20, 0],
      [0x50, 60, 20, 0],
      [0x53, 50, 20, 0],
    ];
    await pokeList(rt, 0, 2, six);
    const kept0 = await u32(rt, vr.sym('vp_nl_kept'));
    await rt.ui.tap('PAGE TRIG', { until: { ms: 100, why: 'the TRIG page' } });
    await rt.session.client.inputButton(button('TRIG 3'), true);
    await rt.ui.wait({ ms: 80, why: 'the trig is held' });
    // one event at a time: the stock encoder filter swallows the first counts after rest
    let turns = 0;
    for (; turns < 150 && (await list(rt, 0, 2))[0]!.note === 48; turns++) {
      await rt.session.client.inputTurn(encoder('ENC A'), 1);
      await rt.ui.wait({ ms: 10, why: 'the gap between encoder events' });
    }
    await rt.session.client.inputButton(button('TRIG 3'), false);
    await rt.ui.wait({ ms: 100, why: 'let go' });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const l = await list(rt, 0, 2);
    const r = { turns, l, kept: (await u32(rt, vr.sym('vp_nl_kept'))) - kept0 };
    console.log(`NLKNOB ${JSON.stringify(r)}`);
    expect(l[0]!.note, `NOT1 moved: ${JSON.stringify(r)}`).toBeGreaterThan(48);
    expect(l.length, 'six entries').toBe(6);
    expect(l.slice(1).map((e) => [e.note, e.vel]), 'the other five notes, relative to NOT1, as they were').toEqual(six.slice(1).map((e) => [e[0], e[1]]));
    expect(r.kept, 'the relative NOTE edit resized the list to four and the guard kept it').toBeGreaterThan(0);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('note knob');
  },
  600_000,
);

test(
  'DT2 1.17 note lists at run time: a bass held across later steps leaves the 6-note trig it passes; notes with their own length end at STOP; a pasted list keeps its order after save and load',
  async () => {
    const rt = await vr.loadSines('runtime-checks');
    await vr.setVoices(rt, 0, 8);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 7', { until: { ms: 30, why: 'a trig on step 6' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const six = [
      [60, 100, 0x7f, 0],
      [0x44, 90, 0x7f, 0],
      [0x47, 80, 30, 0],
      [0x4c, 70, 0x7f, 0],
      [0x50, 60, 10, 0],
      [0x53, 50, 0x7f, 0],
    ];
    await pokeList(rt, 0, 6, six);
    const report: Record<string, unknown> = {};
    // 1. a bass recorded on step 2 and held over steps 3 to 7: what the passed steps keep
    await recordPass(rt, [{ at: STEP2_MS, notes: [36], vel: 80, hold: 5 * STEP_MS }]);
    const after = await list(rt, 0, 6);
    report.passed = { step6: after, step2: await list(rt, 0, 2) };
    console.log(`NLRT passed ${JSON.stringify(report.passed)}`);
    // on a pool track a held note leaves the trigs it passes (cf.voice.hook.rec_pass_clear; a VOICES 1 track clears them, stock)
    expect(after.map((e) => [e.note, e.vel, e.len, e.micro]), `the held bass left the 6-note trig of step 6: ${JSON.stringify(after)}`).toEqual(six);
    // 2. play the 6-note trig (lengths INF on four notes) and STOP: every gate closes
    await pokeList(rt, 0, 6, six);
    await rt.ui.tap('PLAY', { until: { ms: 1200, why: 'step 6 plays' } });
    const playing = (await vr.pool(rt)).gate.filter((g) => g).length;
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    await rt.ui.wait({ ms: 200, why: 'the releases' });
    const gates = (await vr.pool(rt)).gate;
    report.stop = { playing, gates };
    expect(playing, 'the notes of INF length are held while playing').toBeGreaterThanOrEqual(4);
    expect(gates.filter((g) => g).length, `STOP releases every note, INF lengths too: ${JSON.stringify(gates)}`).toBe(0);
    // 3. copy step 6 (hold, FUNC + RECORD), paste on step 10 (FUNC + STOP), save and load: the pasted list in its order
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    for (const [trig, key] of [
      ['TRIG 7', 'RECORD'],
      ['TRIG 11', 'STOP'],
    ] as const) {
      await rt.session.client.inputButton(button(trig), true);
      await rt.ui.wait({ ms: 60, why: 'the trig is held' });
      await rt.ui.tap(key, { until: { ms: 150, why: 'the command' }, held: 'FUNC' });
      await rt.session.client.inputButton(button(trig), false);
      await rt.ui.wait({ ms: 100, why: 'let go' });
    }
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const pasted = (await list(rt, 0, 10)).map((e) => [e.note, e.vel, e.len, e.micro]);
    await savePanelProject(rt);
    await loadPanelProject(rt);
    const back = (await list(rt, 0, 10)).map((e) => [e.note, e.vel, e.len, e.micro]);
    report.paste = { pasted, back };
    console.log(`NLRT ${JSON.stringify(report)}`);
    expect(pasted, 'the pasted list').toEqual(six);
    expect(back, 'the same order after save and load').toEqual(six);
    // 4. a 1-note trig on step 8 after the 6-note trig: the INF notes are no longer the track's latest, STOP still releases them
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 9', { until: { ms: 30, why: 'a trig on step 8' } });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    await rt.ui.tap('PLAY', { until: { ms: 1200 + 3 * STEP_MS, why: 'steps 6 and 8 play' } });
    const playing2 = (await vr.pool(rt)).gate.filter((g) => g).length;
    await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    await rt.ui.wait({ ms: 200, why: 'the releases' });
    const gates2 = (await vr.pool(rt)).gate;
    report.stop2 = { playing: playing2, gates: gates2 };
    console.log(`NLRT stop2 ${JSON.stringify(report.stop2)}`);
    expect(playing2, 'the INF notes sound after the later trig').toBeGreaterThanOrEqual(4);
    expect(gates2.filter((g) => g).length, `STOP after a later trig releases the INF notes: ${JSON.stringify(gates2)}`).toBe(0);
    record(kit.artifacts, 'note-list-runtime', report);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('runtime checks');
  },
  900_000,
);

test(
  'DT2 1.17 note lists: a bass held from step 1 across the later chords on a pool track leaves them (VOICES 1 clears them, stock)',
  async () => {
    const rt = await vr.loadSines('held-bass');
    await vr.setVoices(rt, 0, 8);
    const at = (step: number) => STEP2_MS + (step - 2) * STEP_MS;
    const chordAt = (step: number) => ({ at: at(step), notes: [60, 64, 67], vel: 100, hold: 190 });
    await recordPass(rt, [chordAt(1), chordAt(5), chordAt(9)]);
    const lists = async () => {
      const out: Record<number, { note: number; vel: number; len: number }[]> = {};
      for (let s = 0; s < 16; s++) {
        const n = notesOf(await list(rt, 0, s));
        if (n.length) out[s] = n;
      }
      return out;
    };
    const before = await lists();
    const steps = Object.keys(before).map(Number);
    expect(steps.length, `three chords on three steps (the later ones may land a step late): ${JSON.stringify(before)}`).toBe(3);
    expect(steps[0], 'the first on step 1').toBe(1);
    // the bass from step 1, held over the steps of the other two chords
    const last = steps[2]!;
    await recordPass(rt, [{ at: at(1), notes: [36], vel: 60, hold: (last - 1) * STEP_MS + 80 }]);
    const after = await lists();
    const why = JSON.stringify({ before, after });
    console.log(`NLHELD ${why}`);
    for (const s of steps.slice(1)) expect(after[s], `step ${s}'s chord kept, its velocities and lengths: ${why}`).toEqual(before[s]);
    const bass = after[1]!.find((n) => n.note === 36);
    expect(bass, `the bass on step 1: ${why}`).toBeDefined();
    expect(after[1]!.filter((n) => n.note !== 36), "step 1's chord as it was").toEqual(before[1]);
    expect(bass!.vel, 'the bass velocity').toBe(60);
    expect(bass!.len, 'the bass held over the chords is longer than the chord').toBeGreaterThan(before[1]![0]!.len);
    // VOICES 1: the stock pass-over clear
    await vr.setVoices(rt, 0, 1);
    await recordPass(rt, [{ at: at(1), notes: [36], vel: 60, hold: (last - 1) * STEP_MS + 80 }]);
    expect(notesOf(await list(rt, 0, steps[1]!)), 'VOICES 1: the held note cleared the chord after it (stock)').toEqual([]);
    await rt.session.expectNoFault('held bass');
  },
  600_000,
);
