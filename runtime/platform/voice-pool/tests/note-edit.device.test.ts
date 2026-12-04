import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { expect, test } from 'vitest';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import type { Rt } from '@digi/regression/runtime/panel-waits.ts';
import { button, encoder, oledPng, repoRoot } from '@digi/test-support';
import { HZ, RATE, bytes, hzOf, poke, tone, u32, voiceRig } from './rig.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';

/**
 * NOTE EDIT (src/edit.c, DT2 1.17): in GRID RECORDING, hold a trig and press KEYBOARD; a full-screen core/ui view lists the trig's notes, the
 * knobs edit the selected one, YES adds, FUNC + NO deletes, letting go of the trig leaves. Device test because only the firmware shows it: the
 * held-trig state, the KEYBOARD key, the encoder events and the note pool are the stock firmware's. Screens go to out/runs/note-list/ui
 * (NOTE_EDIT_SHOTS overrides).
 */

const kit = cardRig('dt2', 'note-edit', {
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

const PATTERNS = 0x41776cb8;
const PATTERN_SIZE = 0x1db8c;
const POOL = 0x6a50;
const PATTERN_ON = 0x44f370a0;
const UI_STATES = 0x44f370c0; // *it: UIStates; +0x269 and +0x270 both set = GRID RECORDING (cf.window.fn.grid_rec)
const SHOTS = process.env.NOTE_EDIT_SHOTS ?? path.join(repoRoot(), 'out/runs/note-list/ui');

type Entry = { i: number; note: number; vel: number; len: number; micro: number };

async function poolBase(rt: Rt): Promise<number> {
  const idx = await u32(rt, (await u32(rt, PATTERN_ON)) + 0x138);
  return PATTERNS + idx * PATTERN_SIZE + POOL;
}
async function s16(rt: Rt, addr: number): Promise<number> {
  const w = await u32(rt, addr & ~3);
  const h = addr & 2 ? w & 0xffff : w >>> 16;
  return h >= 0x8000 ? h - 0x10000 : h;
}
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
/** [absolute note, velocity, length] of each note of a list (padding left out). */
function notesOf(l: Entry[]): number[][] {
  if (!l.length || l[0]!.note === 0xff) return [];
  return l.filter((e, k) => k === 0 || e.note !== 0xff).map((e, k) => [k === 0 ? e.note : l[0]!.note + e.note - 0x40, e.vel, e.len]);
}
async function freeEntries(rt: Rt, max: number): Promise<number[]> {
  const pool = await poolBase(rt);
  const free: number[] = [];
  for (let w = 0; w < 256 && free.length < max; w++) {
    const v = await u32(rt, pool + 0x11000 + 4 * w);
    for (let b = 0; b < 32 && free.length < max; b++) if ((v >>> b) & 1) free.push(32 * w + b);
  }
  return free;
}
const be16 = (v: number) => [(v >> 8) & 0xff, v & 0xff];
const be32 = (v: number) => [(v >>> 24) & 0xff, (v >>> 16) & 0xff, (v >>> 8) & 0xff, v & 0xff];
/** Poke a list onto (t, s) as the stock writer links it: the old entries reused, more taken from the free ones (marked used). */
async function pokeList(rt: Rt, t: number, s: number, elems: number[][]) {
  const pool = await poolBase(rt);
  const old = await list(rt, t, s);
  const idx = old.map((x) => x.i);
  if (elems.length > idx.length) idx.push(...(await freeEntries(rt, elems.length - idx.length)));
  for (let k = 0; k < elems.length; k++) {
    const a = pool + 6 * idx[k]!;
    const al = a & ~3;
    const cur = await bytes(rt, al, 12);
    [t, s, ...elems[k]!].forEach((v, j) => (cur[a - al + j] = v));
    await poke(rt, al, cur);
    await poke(rt, pool + 0xd000 + 2 * idx[k]!, be16(k === elems.length - 1 ? -1 : idx[k + 1]!));
    if (k >= old.length) {
      const wa = pool + 0x11000 + 4 * (idx[k]! >> 5);
      await poke(rt, wa, be32((await u32(rt, wa)) & ~(1 << (idx[k]! & 31))));
    }
  }
  for (let k = elems.length; k < old.length; k++) {
    // entries a shorter poke leaves: free again
    await poke(rt, pool + 6 * old[k]!.i, [0xff]);
    const wa = pool + 0x11000 + 4 * (old[k]!.i >> 5);
    await poke(rt, wa, be32((await u32(rt, wa)) | (1 << (old[k]!.i & 31))));
  }
}
async function gridRec(rt: Rt): Promise<boolean> {
  const ui = await u32(rt, UI_STATES);
  const b = await bytes(rt, (ui + 0x268) & ~3, 12);
  const o = (ui + 0x268) & 3;
  return b[o + 1]! !== 0 && b[o + 8]! !== 0;
}

test(
  'DT2 1.17 NOTE EDIT: hold a trig in grid recording and press KEYBOARD: every note listed, knobs edit the selected note, YES adds, FUNC + NO deletes, 16 notes scroll, a full pool or a 16th note refused, letting go leaves; KEYBOARD and a stock trig act as stock outside it',
  async () => {
    const rt = await vr.loadSines('note-edit');
    const stats = async () => [0, 4, 8, 12].map(async (o) => u32(rt, vr.sym('vp_edit_stats') + o));
    const st = async () => Promise.all(await stats());
    mkdirSync(SHOTS, { recursive: true });
    const shot = async (name: string) => {
      const fb = Uint8Array.from(Buffer.from((await rt.session.client.framebufferGet({ data: true })).data_b64 ?? '', 'base64'));
      writeFileSync(path.join(SHOTS, `${name}.png`), oledPng(fb));
    };
    const hold = async (trig: string, down: boolean) => {
      await rt.session.client.inputButton(button(trig), down);
      await rt.ui.wait({ ms: 80, why: down ? 'the trig is held' : 'the trig is let go' });
    };
    const openOn = async (trig: string) => {
      await hold(trig, true);
      await rt.ui.tap('KEYBOARD', { holdMs: 100, until: { ms: 150, why: 'NOTE EDIT opens' } });
    };
    /** Turn `enc` one event at a time (the stock encoder filter swallows the first counts after rest) until `done`; the events it took. */
    const turnUntil = async (enc: string, dir: number, done: () => Promise<boolean>, max = 150) => {
      for (let i = 1; i <= max; i++) {
        await rt.session.client.inputTurn(encoder(enc), dir);
        await rt.ui.wait({ ms: 10, why: 'the gap between encoder events' });
        if (await done()) return i;
      }
      return -1;
    };
    const note8 = async (k: number) => notesOf(await list(rt, 0, 8))[k]!;
    const report: Record<string, unknown> = {};
    await vr.setVoices(rt, 0, 8);

    // grid recording: a trig on step 8 (TRIG 9) and a stock trig on step 2 (TRIG 3); a 5-note list poked onto step 8
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 9', { until: { ms: 30, why: 'a trig on step 8' } });
    await rt.ui.tap('TRIG 3', { until: { ms: 30, why: 'a trig on step 2' } });
    expect(await gridRec(rt), 'grid recording is on').toBe(true);
    const five = [
      [48, 100, 14, 0],
      [0x44, 90, 20, 0],
      [0x47, 0xff, 0xff, 0],
      [0x4c, 70, 30, 0],
      [0x50, 60, 0xff, 0],
    ];
    await pokeList(rt, 0, 8, five);

    // 1. open: the view is up, the stock KEYBOARD toggle did not run (still grid recording)
    await openOn('TRIG 9');
    expect((await st())[0], 'NOTE EDIT opened once').toBe(1);
    await shot('note-edit-5');
    // 2. select note 2 (E), velocity up (B), length down (C), through the stock encoder filter: read back from the pool
    await rt.ui.tap('DOWN', { until: { ms: 60, why: 'note 2' } });
    expect(await turnUntil('ENC B', 1, async () => (await note8(1))[1] !== 90), 'B moves the velocity').toBeGreaterThan(0);
    expect(await turnUntil('ENC C', -1, async () => (await note8(1))[2] !== 20), 'C moves the length').toBeGreaterThan(0);
    const [, vel2, len2] = await note8(1);
    expect(vel2, 'velocity up').toBeGreaterThan(90);
    expect(len2, 'length down').toBeLessThan(20);
    let l = await list(rt, 0, 8);
    report.edited = l;
    expect(notesOf(l), 'note 2 edited; the others as they were').toEqual([
      [48, 100, 14],
      [52, vel2, len2],
      [55, 0xff, 0xff],
      [60, 70, 30],
      [64, 60, 0xff],
    ]);
    expect(new Set(l.map((e) => e.micro)), "every entry carries entry 0's micro").toEqual(new Set([0]));
    await shot('note-edit-edited');
    // 3. note 3 (G3, inherited velocity) pitch +1 (A): to G#3
    await rt.ui.tap('DOWN', { until: { ms: 60, why: 'note 3' } });
    expect(await turnUntil('ENC A', 1, async () => (await note8(2))[0] !== 55), 'A moves the pitch').toBeGreaterThan(0);
    expect(await note8(2), 'note 3 a semitone up, still inherited').toEqual([56, 0xff, 0xff]);
    // 4. FUNC + NO deletes note 3; YES adds a note above the highest (65, inherited)
    await rt.ui.tap('NO', { held: 'FUNC', until: { ms: 100, why: 'delete' } });
    expect(notesOf(await list(rt, 0, 8)).map((n) => n[0]), 'note 3 deleted').toEqual([48, 52, 60, 64]);
    await rt.ui.tap('YES', { until: { ms: 100, why: 'add' } });
    l = await list(rt, 0, 8);
    expect(notesOf(l), 'a note added above the highest, velocity and length from the trig').toEqual([
      [48, 100, 14],
      [52, vel2, len2],
      [60, 70, 30],
      [64, 60, 0xff],
      [65, 0xff, 0xff],
    ]);
    await shot('note-edit-added');
    expect(await gridRec(rt), 'KEYBOARD did not end grid recording').toBe(true);
    // 5. letting go of the trig leaves; the trig and its list stay
    await hold('TRIG 9', false);
    await rt.ui.wait({ ms: 100, why: 'the view closes' });
    expect((await st())[3], 'closed once').toBe(1);
    expect(notesOf(await list(rt, 0, 8)).length, 'the trig keeps its five notes').toBe(5);

    // 6. 16 notes: the list scrolls; a 17th is refused
    const sixteen = Array.from({ length: 16 }, (_, k) => (k === 0 ? [48, 40, 10, 0] : [0x40 + k, 10 + 7 * k, 5 + 3 * k, 0]));
    await pokeList(rt, 0, 8, sixteen);
    await openOn('TRIG 9');
    await shot('note-edit-16-top');
    const sel = async () => u32(rt, vr.sym('vp_edit_stats') + 16);
    expect(await turnUntil('LEVEL', 1, async () => (await sel()) === 15, 400), 'DATA ENTRY selects down to the last note').toBeGreaterThan(0);
    await shot('note-edit-16-scrolled');
    const refused = (await st())[2]!;
    await rt.ui.tap('YES', { until: { ms: 100, why: 'add a 17th' } });
    expect((await st())[2], 'the 17th note refused').toBe(refused + 1);
    expect((await list(rt, 0, 8)).length, 'still 16 entries').toBe(16);
    await shot('note-edit-16-max');
    await hold('TRIG 9', false);
    await rt.ui.wait({ ms: 100, why: 'the view closes' });

    // 7. a full pool: no free entry; YES writes nothing, the list stays well formed
    await pokeList(rt, 0, 8, five);
    const pool = await poolBase(rt);
    const bitmap = await bytes(rt, pool + 0x11000, 0x400);
    await poke(rt, pool + 0x11000, Array.from({ length: 0x400 }, () => 0));
    await openOn('TRIG 9');
    await rt.ui.tap('YES', { until: { ms: 100, why: 'add with a full pool' } });
    expect((await st())[2], 'refused for want of entries').toBe(refused + 2);
    expect(notesOf(await list(rt, 0, 8)).map((n) => n[0]), 'the list as it was').toEqual([48, 52, 55, 60, 64]);
    await shot('note-edit-pool-full');
    await hold('TRIG 9', false);
    await rt.ui.wait({ ms: 100, why: 'the view closes' });
    await poke(rt, pool + 0x11000, bitmap);

    // 8. outside the view: the stock trig on step 2 (four entries, every byte 0xff: the track's note, velocity and length) edits as stock: a held-trig
    // turn of the TRIG page's VEL (B) sets the velocity of all four entries. A burst of events: the stock encoder filter swallows the first counts after rest.
    const before = await list(rt, 0, 2);
    expect(before.length, 'a stock trig: four entries').toBe(4);
    await rt.ui.tap('PAGE TRIG', { until: { ms: 100, why: 'the TRIG page' } });
    await hold('TRIG 3', true);
    await shot('note-edit-stock-held');
    report.stockTurns = await turnUntil('ENC B', 1, async () => (await list(rt, 0, 2))[0]!.vel !== 0xff);
    await shot('note-edit-stock-turned');
    const mid = await list(rt, 0, 2);
    await hold('TRIG 3', false);
    const after = await list(rt, 0, 2);
    report.stockTrig = { before, mid, after };
    writeFileSync(path.join(SHOTS, 'note-edit-report.json'), JSON.stringify(report));
    expect(after.length, 'still four entries').toBe(4);
    expect((await st())[0], 'no NOTE EDIT without KEYBOARD').toBe(3);
    expect(after[0]!.vel, 'the stock VEL turn set a velocity').not.toBe(0xff);
    expect(new Set(after.map((e) => e.vel)).size, 'on every entry, as stock').toBe(1);
    // 8b. NOTE EDIT on that trig: one row, the track's note; YES adds a note a semitone above it, element 0 keeps taking the track's note
    await openOn('TRIG 3');
    await shot('note-edit-stock-trig');
    await rt.ui.tap('YES', { until: { ms: 100, why: 'add' } });
    const added = await list(rt, 0, 2);
    report.stockTrigAdded = added;
    expect(added.map((e) => e.note), "element 0 still the track's note, the new note 0x40 + 1").toEqual([0xff, 0x41, 0xff, 0xff]);
    await hold('TRIG 3', false);
    await rt.ui.wait({ ms: 100, why: 'the view closes' });
    expect((await list(rt, 0, 2)).length, 'the trig stays').toBe(4);
    // 9. KEYBOARD with no trig held: the stock toggle (keyboard mode, which ends grid recording)
    await rt.ui.tap('KEYBOARD', { holdMs: 100, until: { ms: 200, why: 'stock KEYBOARD' } });
    expect(await gridRec(rt), 'KEYBOARD without a held trig: stock keyboard mode, grid recording ends').toBe(false);
    expect((await st())[0], 'no NOTE EDIT').toBe(4);
    report.stats = await st();
    record(kit.artifacts, 'note-edit', report);
    writeFileSync(path.join(SHOTS, 'note-edit-report.json'), JSON.stringify(report));
    console.log(`NOTEEDIT ${JSON.stringify(report)}`);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('note edit');
  },
  900_000,
);

test(
  'DT2 1.17 NOTE EDIT: a note\'s velocity and length edited in the view play back (PCM: its level and its time against the trig\'s other note)',
  async () => {
    const rt = await vr.loadSines('note-edit-play');
    await vr.setVoices(rt, 0, 8);
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording' } });
    await rt.ui.tap('TRIG 3', { until: { ms: 30, why: 'a trig on step 2' } });
    // C3 and C4 (220 and 440 Hz on the sine), both velocity 100 and length 40
    await pokeList(rt, 0, 2, [
      [48, 100, 40, 0],
      [0x4c, 100, 40, 0],
    ]);
    const second = async () => {
      const l = await list(rt, 0, 2);
      return l[1]!;
    };
    await rt.session.client.inputButton(button('TRIG 3'), true);
    await rt.ui.wait({ ms: 80, why: 'the trig is held' });
    await rt.ui.tap('KEYBOARD', { holdMs: 100, until: { ms: 150, why: 'NOTE EDIT opens' } });
    await rt.ui.tap('DOWN', { until: { ms: 60, why: 'note 2' } });
    const turn = async (enc: string, dir: number, done: () => Promise<boolean>) => {
      for (let i = 0; i < 400 && !(await done()); i++) {
        await rt.session.client.inputTurn(encoder(enc), dir);
        await rt.ui.wait({ ms: 10, why: 'the gap between encoder events' });
      }
    };
    await turn('ENC B', -1, async () => (await second()).vel <= 40);
    await turn('ENC C', -1, async () => (await second()).len <= 12);
    await rt.ui.tap('NO', { until: { ms: 100, why: 'NOTE EDIT closes' } });
    await rt.session.client.inputButton(button('TRIG 3'), false);
    await rt.ui.wait({ ms: 100, why: 'let go' });
    await rt.ui.tap('RECORD', { until: { ms: 100, why: 'grid recording off' } });
    const edited = await list(rt, 0, 2);
    expect(edited[1]!.vel, `the edit reached the pool: ${JSON.stringify(edited)}`).toBeLessThanOrEqual(40);
    expect(edited[1]!.len, 'and its length').toBeLessThanOrEqual(12);
    expect([edited[0]!.vel, edited[0]!.len], 'note 1 as it was').toEqual([100, 40]);
    // play one round: C4 (the edited note) is softer and ends sooner than C3
    await sendAmp(rt);
    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const x = await vr.capture(rt, 'note-edit-play', async () => {
      await rt.ui.tap('PLAY', { until: { ms: 1000, why: 'step 2 plays' } });
      await rt.ui.tap('STOP', { until: { ms: 300, why: 'stopped' } });
    });
    const env = (hz: number) => {
      const out: number[] = [];
      for (let i = 0; i + 2400 <= x.length; i += 240) out.push(tone(x, hz, i, i + 2400));
      return out;
    };
    const a = env(hzOf(HZ.t1, 48));
    const b = env(hzOf(HZ.t1, 60));
    const pa = Math.max(...a);
    const pb = Math.max(...b);
    const ms = (e: number[], p: number) => e.filter((v) => v >= p / 2).length * 5;
    const r = { pa, pb, ratio: pb / pa, msA: ms(a, pa), msB: ms(b, pb), edited, rate: RATE };
    console.log(`NLEDITPLAY ${JSON.stringify(r)}`);
    expect(r.ratio, `the edited note plays at its lower velocity: ${JSON.stringify(r)}`).toBeLessThan(0.5);
    expect(r.ratio, 'but it plays').toBeGreaterThan(0.02);
    expect(r.msB, `and for its shorter length: ${JSON.stringify(r)}`).toBeLessThan(r.msA - 100);
    await vr.setVoices(rt, 0, 1);
    await rt.session.expectNoFault('note edit play');
  },
  600_000,
);

/** AMP: ADSR with REL 8 on track 1 (a note ends about 50 ms after its length). */
async function sendAmp(rt: Rt) {
  await sendCc(rt, 1, 83, 8);
  await sendCc(rt, 1, 87, 127);
  await rt.ui.wait({ ms: 200, why: 'the smoothed value reaches the frame' });
}
