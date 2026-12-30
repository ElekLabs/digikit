import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { pollUntil, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { memory } from '@digi/regression/runtime/memory.ts';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { RATE, captureNote, trackApi, until, type Capture } from './shot-support.ts';
import { clickFrames, pcmWav } from './shot-signals.ts';
import { replaceSlotOne, selectStockSampler } from './stock-sampler.ts';

// DT2 1.17: the pair gate of the stock pan stage (finding 112) for our machine against the stock sampler on the same file. The stock note start writes the gate 0 for a track that
// plays our machine. The dispatch code sets it to 1 after a render that returns DK_STEREO; the block hook of core/dsp-voice sets it before the first voice of the block for a machine whose
// render has returned that since it loaded. So the first stereo note after a load starts summed (the two planes mixed into both outputs) and every later note is split from its first frame. The reference is the stock
// sampler on track 1 playing the same file, and what only the firmware shows is how its pan stage treats the first block of a note.
//
// The file is a steady level with a click at the start and further clicks: L +8000 with clicks to 30000 at frames 0, 100, 400, 1600; R -4000 with clicks to -15000 at 0 and 2400
// (R is -L/2 on the first block, so the two planes do not cancel when they are summed; a mono file: L only). A block 0 gate fault shows as the steady level of one output away from
// stock's, or a lost click. Each note is found by its first click on each output; every note of a case is compared to the stock note of the same case at 4-frame steps.
//
// Comparison (measured, finding 112): a note of ours against the stock note of the same case. The steady level between the clicks matches within 0.0001 on a repeated note, so the
// tolerance is 0.002 (the level is about 0.017); the click edges are not compared sample by sample (the stock voice smooths an edge over a frame or two, ours does not), the peak of
// each click is, within 0.005 (measured 0.0034 on a peak of 0.066). Frames from CLICK_BEFORE before a click to CLICK_AFTER after it are left out of the level comparison. The first
// note after a machine change is compared from SKIP: the stock voice ramps its level in over about 100 frames (measured 0.0011 at frame 32, 0.0162 at 96).
// Our first stereo note after the machine loaded, measured (finding 112 section 4): frames 0 to 31 carry (L + R) / 2 of a later note on both outputs, so both planes are heard from
// frame 0; from frame 64 it is the later note sample for sample (as on main before the block hook). Both are asserted; the frames between, where the pan stage changes over, are not.
// Then the track goes back to the stock sampler: what only the firmware shows there is the gate record its own note start leaves (stereo file 1, mono file 0) and two outputs that
// start together, with the hook running over every track. Those notes are not compared with the notes before: the knob values of our machine stay on the track. The outputs of
// the first stock note after our machine do not start together; that is open in finding 112 section 5 (it happens without the block hook too), so only its gate record and its
// steady level are asserted.

const FOLDER = 'pairgate';
const FRAMES = 24000;
const LEVEL = 8000;
const PEAK = 30000;
const CLICKS_L = [0, 100, 400, 1600];
const CLICKS_R = [0, 2400];
const WINDOW = 3200;
const STEP = 4;
const SKIP = 100;
const TOL = 0.002;
const PEAK_TOL = 0.005;
const CLICK_BEFORE = 6;
const CLICK_AFTER = 32;
const MIN_APART = 64;
/** Frames from a press to the first output frame (measured below this), and the frames after the last press that one note needs. */
const LATENCY = 18000;
const TAIL = LATENCY + 4000;
const CASES = [
  { name: 'first', presses: [0] },
  { name: 'repeat', presses: [0] },
  { name: 'retriggered while playing', presses: [0, 18000] },
  { name: 'choked then new', presses: [0, 6000, 40000] },
];

function planeWith(clicksAt: number[], base: number, peak: number): Int16Array {
  const out = new Int16Array(FRAMES).fill(base);
  for (const s of clicksAt) out.fill(peak, s, s + 16);
  return out;
}
const STEREO = pcmWav(RATE, [planeWith(CLICKS_L, LEVEL, PEAK), planeWith(CLICKS_R, -LEVEL / 2, -PEAK / 2)]);
const MONO = pcmWav(RATE, [planeWith(CLICKS_L, LEVEL, PEAK)]);
/** Constant-level files for the return to the stock machine (each its own length, so the slot table tells them apart from the click files). */
const DC_STEREO_FRAMES = 20000;
const DC_MONO_FRAMES = 16000;
const dcPlane = (frames: number, level: number) => new Int16Array(frames).fill(level);
const DC_STEREO = pcmWav(RATE, [dcPlane(DC_STEREO_FRAMES, LEVEL), dcPlane(DC_STEREO_FRAMES, -LEVEL)]);
const DC_MONO = pcmWav(RATE, [dcPlane(DC_MONO_FRAMES, LEVEL)]);
/** The pair gate record of track 1 (the even voice, word +0xd8). */
const GATE_ADDRESS = 0x2507c4;
/** Largest step between two frames of the steady level; a gate that changes at a block boundary steps by about the level itself (0.017). */
const STEP_MAX = 0.002;
/** How far the stock sampler's own two outputs differ on a mirrored or a mono file (measured 6e-6; a lost block differs by about the level, 0.017). */
const STOCK_PAIR_TOL = 1e-5;
/** Frames of one DSP block. */
const BLOCK = 32;
/** The first frame from which our first stereo note after a load is the later note (measured, finding 112). */
const SPLIT = 64;
/** How far two of our notes of one file differ where they should be equal (measured 0). */
const NOTE_TOL = 1e-5;
/** Frames of a note after its start where the stock voice ramps its first note in. */
const RAMP = 128;

interface Dc {
  onset: [number, number];
  l: Float32Array;
  r: Float32Array;
  gate: number;
}

/** One note of a constant-level file on the stock machine: where each output starts, and the gate record while it plays. */
async function playDc(runtime: Pick<TestRuntime, 'session' | 'clock'>, file: string): Promise<Dc> {
  const mem = memory(runtime.session);
  let gate = -1;
  const clip = await captureNote(runtime, file, async (clock) => {
    const t0 = await clock();
    await until(clock, t0 + LATENCY + 1500);
    const g = await mem.dsp(GATE_ADDRESS, 4);
    expect(g.unknown, `${file}: the gate record is readable`).toBe(0);
    gate = Buffer.from(g.hex, 'hex').readUInt32LE(0);
    await until(clock, t0 + TAIL);
  });
  const from = clip.pressedAt ?? 0;
  const first = (x: Float32Array) => {
    for (let i = from; i < x.length; i++) if (Math.abs(x[i]!) > 1e-4) return i;
    return -1;
  };
  return { onset: [first(clip.l), first(clip.r)], l: clip.l, r: clip.r, gate };
}

interface Note {
  /** The frame of the capture where file frame 0 of this note plays (from the click at file frame 100 on L). */
  origin: number;
  /** The clicks found for this note on L and on R (the stock voice may ramp its first note in, so its click on frame 0 is below the threshold). */
  clicks: [number, number];
  l: Float32Array;
  r: Float32Array;
}

/** Press TRIG 1 at each of `presses` (frames after the first), capture, and return the note each press made. A note is found by the click at file frame 100 of L: every note of a case
 * has the clicks of the file, in order, so note k owns the clicks k * n on. `first`: the one note of the case whose click on frame 0 the stock voice may ramp away: its clicks are
 * counted from the end. */
async function play(runtime: Pick<TestRuntime, 'session' | 'clock'>, file: string, presses: number[], channels: 1 | 2, first: boolean): Promise<Note[]> {
  const { session } = runtime;
  const press = (down: boolean) => session.client.inputButton(session.key('TRIG 1'), down);
  const clip: Capture = await captureNote(runtime, file, async (clock) => {
    const t0 = await clock();
    for (const d of presses.slice(1)) {
      await until(clock, t0 + d);
      await press(false);
      await press(true);
    }
    await until(clock, t0 + presses.at(-1)! + TAIL);
  });
  const from = clip.pressedAt ?? 0;
  const out = [clip.l, clip.r];
  const per = [CLICKS_L.length, channels === 2 ? CLICKS_R.length : CLICKS_L.length];
  const found = out.map((x) => {
    let peak = 0;
    for (let i = from; i < x.length; i++) peak = Math.max(peak, Math.abs(x[i]!));
    return clickFrames(x, peak / 2, MIN_APART, from);
  });
  if (!first) for (const c of [0, 1]) expect(found[c]!.length, `${file}: output ${c} has ${per[c]} clicks a note: ${JSON.stringify(found[c])}`).toBe(per[c]! * presses.length);
  // the click at file frame 100 on L
  const idxL = CLICKS_L.indexOf(100);
  const pick = (c: number, k: number, idx: number) => (first ? found[c]!.at(idx - per[c]!)! : found[c]![k * per[c]! + idx]!);
  return presses.map((_, k) => ({
    origin: pick(0, k, idxL) - 100,
    clicks: [found[0]!.length, found[1]!.length] as [number, number],
    l: out[0]!,
    r: out[1]!,
  }));
}

const sample = (n: Note, c: 0 | 1, i: number) => (c === 0 ? n.l : n.r)[n.origin + i] ?? 0;

/** The largest difference between two notes on one output over the window (4-frame steps) from frame `skip` after the note's origin, leaving out the frames around a click, and
 * the largest difference between the peaks of the clicks (a click on file frame 0 is skipped when `skip` is set: the stock note ramps it away). */
function worst(a: Note, b: Note, c: 0 | 1, skip: number, at: number[]): { level: number; peak: number } {
  let level = 0;
  for (let i = skip; i < WINDOW; i += STEP) {
    if (at.some((k) => i >= k - CLICK_BEFORE && i < k + CLICK_AFTER)) continue;
    level = Math.max(level, Math.abs(sample(a, c, i) - sample(b, c, i)));
  }
  let peak = 0;
  const top = (n: Note, k: number) => {
    let m = 0;
    for (let i = k - 4; i < k + 16; i++) m = Math.max(m, Math.abs(sample(n, c, i)));
    return m;
  };
  for (const k of at) if (k >= skip || skip === 0) peak = Math.max(peak, Math.abs(top(a, k) - top(b, k)));
  return { level, peak };
}

runtimeTests(
  'DT2 pair gate: our stereo machine plays both outputs from the first frame of every note, as the stock sampler does',
  async (runtime) => {
    const { session, dk } = runtime;
    const art = liveArtifacts(session, 'shot-pair-gate');
    const api = trackApi(runtime);
    await installWithDebug(runtime, 'digikit/shot', 'test/track-select', 'test/stock-pool');
    const smp = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => smp.hash(data) });
    await backend.mkdir(FOLDER);
    // alphabetical: the stock browser's first file is the stereo one, the row below it the mono one
    const files = [
      { n: 'a-stereo', wav: STEREO, channels: 2 as const, want: { bytes: FRAMES * 2, stereo: 1 } },
      { n: 'b-mono', wav: MONO, channels: 1 as const, want: { bytes: FRAMES * 2, stereo: 0 } },
    ];
    // after the two click files in the stock browser's order: the constant-level files for the return to the stock machine
    const dc = [
      { n: 'c-dc-stereo', wav: DC_STEREO, want: { bytes: DC_STEREO_FRAMES * 2, stereo: 1 } },
      { n: 'd-dc-mono', wav: DC_MONO, want: { bytes: DC_MONO_FRAMES * 2, stereo: 0 } },
    ];
    for (const f of [...files, ...dc]) await backend.put(FOLDER, prepareUpload(smp, `${f.n}.wav`, f.wav));
    const log: Record<string, unknown> = {};

    /** The four cases of one file, in order, on whatever machine the track plays now. */
    async function series(label: string, channels: 1 | 2): Promise<Note[][]> {
      const notes: Note[][] = [];
      for (const c of CASES) notes.push(await play(runtime, path.join(art, `${label}-${c.name.replace(/ /g, '-')}.wav`), c.presses, channels, c.name === 'first'));
      log[label] = notes.map((n, i) => ({ case: CASES[i]!.name, notes: n.map((x) => ({ origin: x.origin, clicks: x.clicks })) }));
      record(art, 'pair-gate', log);
      return notes;
    }

    // the stock sampler: the stereo file, then the mono file
    await selectStockSampler(runtime);
    const root = await replaceSlotOne(runtime, files[0]!.want, { remembered: false });
    const stockStereo = await series('stock-stereo', 2);
    await replaceSlotOne(runtime, files[1]!.want, { remembered: true, rootTitle: root });
    const stockMono = await series('stock-mono', 1);
    /** Two notes of each constant-level file on the stock machine: [stereo, mono]. */
    async function dcSeries(label: string, firstRows: number, rootTitle: string): Promise<Dc[][]> {
      const out: Dc[][] = [];
      for (const [k, f] of dc.entries()) {
        // the stock browser opens on the file slot 1 holds (after our machine: the mono constant file, one row below the stereo one)
        await replaceSlotOne(runtime, f.want, { remembered: true, rootTitle, rows: k === 0 ? firstRows : 1 });
        const notes: Dc[] = [];
        for (const n of [1, 2]) notes.push(await playDc(runtime, path.join(art, `${label}-${f.n}-${n}.wav`)));
        out.push(notes);
      }
      log[label] = out.map((x) =>
        x.map((n) => {
          const block = (y: Float32Array) => Math.max(...Array.from(y.subarray(n.onset[0], n.onset[0] + BLOCK), Math.abs));
          return { onset: n.onset, gate: n.gate, firstBlock: [block(n.l), block(n.r)], at300: [n.l[n.onset[0] + 300], n.r[n.onset[0] + 300]] };
        }),
      );
      record(art, 'pair-gate', log);
      return out;
    }
    const stockDc = await dcSeries('stock-dc', 1, root);

    // our machine on the same files
    await selectDynamicMachine(runtime, art);
    const ours: Record<string, Note[][]> = {};
    for (const f of files) {
      expect(await api.select(`/${FOLDER}/${f.n}`, 0), `${f.n}: select`).toBe(0);
      await pollUntil(runtime.clock, () => api.status(0), (st) => st.state === 3 || st.state < 0, {
        withinMs: 120_000,
        intervalMs: 20,
        message: () => `${f.n}: track 0 did not become ready`,
      });
      ours[f.n] = await series(`ours-${f.n}`, f.channels);
    }

    // ours against stock, per case and note, both outputs
    const per2 = (channels: 1 | 2) => (channels === 2 ? CLICKS_R.length : CLICKS_L.length);
    const numbers: unknown[] = [];
    const check = (name: string, got: Note[][], ref: Note[][], channels: 1 | 2) => {
      CASES.forEach((c, i) => {
        got[i]!.forEach((note, k) => {
          const first = i === 0 && k === 0;
          // the one note that plays before the machine has said it is stereo: the first stereo note after the load
          const unlearned = first && channels === 2;
          const what = `${name}, ${c.name}, note ${k + 1}`;
          // both outputs start on the same frame, a click at frame 0 on each
          // Both outputs play their plane from frame 0: over the first frames of the stereo file R = -L/2 (the click on file frame 0 included), so L(i) + 2 R(i) = 0 sample for
          // sample from the first frame of the note; a mono file plays on both, L(i) - R(i) = 0. A summed or late block breaks this at once.
          for (let n = 0; n < (unlearned ? 0 : CLICK_AFTER); n++) {
            const sum = channels === 2 ? sample(note, 0, n) + 2 * sample(note, 1, n) : sample(note, 0, n) - sample(note, 1, n);
            expect(Math.abs(sum), `${what}: L and R are the same frame at note frame ${n}`).toBeLessThanOrEqual(1e-6);
          }
          if (unlearned) {
            // the same file on the same machine one note later: split from frame 0 (asserted by its own case)
            const later = got[1]![0]!;
            for (const ch of [0, 1] as const) {
              for (let n = 0; n < BLOCK; n++) {
                const mix = (sample(later, 0, n) + sample(later, 1, n)) / 2;
                expect(Math.abs(sample(note, ch, n) - mix), `${what}: output ${ch} carries both planes at note frame ${n}`).toBeLessThanOrEqual(NOTE_TOL);
              }
              for (let n = SPLIT; n < WINDOW; n++)
                expect(Math.abs(sample(note, ch, n) - sample(later, ch, n)), `${what}: output ${ch} is the later note at note frame ${n}`).toBeLessThanOrEqual(NOTE_TOL);
            }
          } else if (first) expect(note.clicks, `${what}: the click on file frame 0 is played on both outputs (a lost one is the first block silent)`).toEqual([CLICKS_L.length, per2(channels)]);
          for (const ch of [0, 1] as const) {
            const w = worst(note, ref[i]![k]!, ch, first ? SKIP : 0, ch === 0 || channels === 1 ? CLICKS_L : CLICKS_R);
            numbers.push({ what, output: ch, ...w });
            record(art, 'pair-gate-numbers', numbers);
            expect(w.level, `${what}: output ${ch} level within ${TOL} of stock (from frame ${first ? SKIP : 0})`).toBeLessThanOrEqual(TOL);
            expect(w.peak, `${what}: output ${ch} click peaks within ${PEAK_TOL} of stock`).toBeLessThanOrEqual(PEAK_TOL);
          }
        });
      });
    };
    check('stereo file', ours['a-stereo']!, stockStereo, 2);
    check('mono file', ours['b-mono']!, stockMono, 1);

    // The track goes back to the stock machine and plays the constant-level files, two notes each.
    await selectStockSampler(runtime);
    const back = await dcSeries('stock-dc-after', -1, root);
    for (const [when, series2] of [['before our machine', stockDc], ['after our machine', back]] as const) {
      series2.forEach((notes, k) => {
        const { n: name, want } = dc[k]!;
        notes.forEach((n, j) => {
          const what = `${name} ${when}, note ${j + 1}`;
          expect(n.gate, `${what}: the gate record the stock note start wrote`).toBe(want.stereo);
          const at = n.onset[0];
          expect(at, `${what}: the output starts`).toBeGreaterThan(0);
          // open (finding 112 section 5): on the first stock note after our machine the two outputs do not start on the same frame
          if (when === 'before our machine' || j === 1) {
            expect(n.onset[1], `${what}: both outputs start on the same frame`).toBe(at);
            // the stereo file is mirrored (R = -L), the mono one plays on both (R = L): a lost block on either output breaks this
            const sign = want.stereo ? 1 : -1;
            for (let f = 0; f < BLOCK; f++) expect(Math.abs(n.l[at + f]! + sign * n.r[at + f]!), `${what}: L and R are the same frame at ${f}`).toBeLessThanOrEqual(STOCK_PAIR_TOL);
          }
          for (const x of [n.l, n.r]) {
            // the first note ramps in; a later one plays its first block at the level of the file
            if (j === 1) expect(Math.max(...Array.from(x.subarray(at, at + BLOCK), Math.abs)), `${what}: the first block is played`).toBeGreaterThan(0.5 * Math.abs(x[at + 300]!));
            for (let f = RAMP; f < 1000; f++) expect(Math.abs(x[at + f]! - x[at + f - 1]!), `${what}: no step at frame ${f}`).toBeLessThanOrEqual(STEP_MAX);
          }
        });
      });
    }
    await session.expectNoFault('pair gate proof');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
