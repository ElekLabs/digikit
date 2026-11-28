import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, readCapture, selectDynamicMachine, trackApi } from './wave-support.ts';
import { amplitude, maxStep, pitch, sineTable, wav } from './wave-signals.ts';

// jrs/wave in the device-test image (patch set `devtest`) with core/voice-pool on the DT2 1.17 emulator: a run-time machine track takes the 16
// voices (VOICES 16) and, with PARA, 16 second notes through WAVE's `_wave_note2` (the dispatch calls the entry the render offers,
// sdk/dsp/contract/dk_para.inc). What only the firmware shows: the block interrupt's frame, the machines dispatch on the DSP and the sound. Notes
// come in over USB MIDI on channel 1. Captures and the report are written to out/runs/wave-pool/.
const FOLDER = 'wavepool';
const DSP_FRAME = 0x2558dc; // the DSP's copy of the block frame (halfwords little endian)
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler (what core/health reads)
const BUDGET = 1e9 / 1500;
const VEL = 40;
const SYMBOLS = [ 'vp_voices', 'vp_para', 'vp_analog', 'vp_log', 'vp_log_n', 'vp_owner', 'vp_gate', 'vp_pair', 'vp_stats'];

runtimeTests(
  'WAVE on the voice pool: 16 voices, 32 PARA notes at their pitches, Nina stealing, no clicks, ANALOG, the DSP cost',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'wave-pool');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/wave', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, SYMBOLS);
    await selectDynamicMachine(runtime, artifacts);
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/wave-pool');
    mkdirSync(shots, { recursive: true });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'sine.wav', wav(sineTable(4))));
    expect(await api.select(`/${FOLDER}/sine`, 0), 'the sine takes entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);

    const sym = (n: string) => planSymbol(plan, n);
    const poke = (name: string, i: number, v: number) =>
      session.client.call('mem.cf.write', { addr: sym(name) + i, hex: v.toString(16).padStart(2, '0') });
    const bytes = async (name: string, n: number): Promise<number[]> => {
      const out: number[] = [];
      for (const w of await mem.words(sym(name), Math.ceil(n / 4))) out.push(w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff);
      return out.slice(0, n);
    };
    const stats = () => mem.words(sym('vp_stats'), 4);
    const log = async () => {
      const n = await mem.cf(sym('vp_log_n'));
      const raw = await bytes('vp_log', 32 * 8);
      const out = [];
      for (let i = Math.max(0, n - 32); i < n; i++) {
        const o = (i % 32) * 8;
        out.push({ track: raw[o + 4]!, slot: raw[o + 5]!, note: raw[o + 6]!, how: raw[o + 7]! });
      }
      return out;
    };
    /** The pitch words of the 16 slots in the frame the DSP played. */
    const pitchWords = async (): Promise<number[]> => {
      const b = Buffer.from((await mem.dsp(DSP_FRAME, 0x40)).hex, 'hex');
      return Array.from({ length: 16 }, (_, k) => b.readUInt16LE(0x02 + 2 * k));
    };
    const dspCycles = async (n = 40): Promise<number> => {
      let sum = 0;
      for (let i = 0; i < n; i++) {
        sum += await mem.cf(REC);
        await ui.settle(5, 'the next DSP blocks');
      }
      return sum / n;
    };
    const notes = async (list: number[], on: boolean) => {
      for (const n of list) {
        if (on) await sendNote(runtime, 1, n, VEL);
        else await sendNoteOff(runtime, 1, n);
        await ui.settle(4, 'the next MIDI note in another block');
      }
    };
    const capture = async (name: string, play: () => Promise<void>): Promise<Float32Array> => {
      const file = path.join(shots, `${name}.wav`);
      await session.client.call('pcm.tap', { action: 'start' });
      await session.client.call('pcm.tap', { action: 'capture', path: file });
      try {
        await play();
      } finally {
        await session.client.call('pcm.tap', { action: 'capture_stop' });
      }
      return readCapture(file).l;
    };
    const report: Record<string, unknown> = {};
    const fresh = await dspCycles(); // before the first note: no voice of the machine runs yet

    // ---- the reference: one note 60 on VOICES 1 -----------------------------------------------------------------------------------------
    const one = await capture('one', async () => {
      await notes([60], true);
      await ui.settle(500, 'the note sounds');
      await notes([60], false);
    });
    const f60 = pitch(one, one.length - 0.3 * RATE);
    await ui.settle(600, 'the release');
    const hz = (n: number) => f60 * 2 ** ((n - 60) / 12);
    /** Each note's component against the quarter tones beside it, over the last second of `x`. */
    const tones = (x: Float32Array, list: number[]) =>
      list.map((n) => {
        const [from, to] = [x.length - RATE, x.length];
        const on = amplitude(x, hz(n), from, to);
        const side = Math.max(amplitude(x, hz(n) * 2 ** (1 / 24), from, to), amplitude(x, hz(n) * 2 ** (-1 / 24), from, to));
        return { n, on, side };
      });
    report.f60 = f60;

    // ---- VOICES 16: 16 notes on the 16 slots, each at its pitch ------------------------------------------------------------------------------
    await poke('vp_voices', 0, 16);
    const sixteen = [...Array(16).keys()].map((i) => 48 + 2 * i);
    const s16 = await stats();
    const x16 = await capture('sixteen', async () => {
      await notes(sixteen, true);
      await ui.settle(1300, 'the 16 notes sound');
    });
    const owner = await bytes('vp_owner', 16);
    const gate = await bytes('vp_gate', 16);
    const words16 = (await pitchWords()).slice().sort((a, b) => a - b);
    const cycles16 = await dspCycles();
    const t16 = tones(x16, sixteen);
    const slots16 = (await log()).slice(-16).map((l) => [l.note, l.slot]);
    report.sixteen = { owner, gate, words: words16, slots: slots16, tones: t16, cycles: cycles16 - fresh, total: cycles16 };
    const why16 = JSON.stringify(report.sixteen);
    expect(gate, `all 16 slots held: ${why16}`).toEqual(Array(16).fill(1));
    expect(owner, `all 16 slots are track 1: ${why16}`).toEqual(Array(16).fill(0));
    expect(words16, `each slot has its note: ${why16}`).toEqual(sixteen.map((n) => n << 8));
    for (const t of t16) expect(t.on, `note ${t.n} sounds at its pitch: ${why16}`).toBeGreaterThan(3 * t.side + 1e-4);
    expect((await stats())[1], 'no steal').toBe(s16[1]);

    // ---- Nina stealing: three notes let go, two new ones take the oldest released slots; the held ones stay --------------------------------
    const slotOf = new Map((await log()).slice(-16).map((l) => [l.note, l.slot]));
    const gone = [sixteen[3]!, sixteen[5]!, sixteen[8]!];
    const stealBefore = await stats();
    const xs = await capture('steal', async () => {
      await notes(gone, false);
      await ui.settle(150, 'the three notes release');
      await notes([81, 83], true);
      await ui.settle(400, 'the new notes sound');
    });
    const taken = (await log()).slice(-2).map((l) => l.slot);
    const stealAfter = await stats();
    // the join of the new notes against the steady chord before the note-offs
    const steady = maxStep(xs, 0, Math.round(0.05 * RATE));
    const join = maxStep(xs, Math.round(0.05 * RATE), xs.length);
    report.steal = { taken, want: [slotOf.get(gone[0]!), slotOf.get(gone[1]!)], steady, join, steals: stealAfter[1]! - stealBefore[1]! };
    const whyS = JSON.stringify(report.steal);
    expect(taken, `the new notes take the oldest released slots: ${whyS}`).toEqual([slotOf.get(gone[0]!), slotOf.get(gone[1]!)]);
    expect(stealAfter[1], `no held note is cut: ${whyS}`).toBe(stealBefore[1]);
    expect(join, `no click when the notes leave and join: ${whyS}`).toBeLessThan(1.5 * steady + 0.002);
    await notes([...sixteen.filter((n) => !gone.includes(n)), 81, 83], false);
    await ui.settle(1500, 'everything releases');
    expect(await bytes('vp_gate', 16), 'nothing held').toEqual(Array(16).fill(0));

    // ---- PARA TIME: 32 notes, 16 voices with a second note each, every one at its pitch ----------------------------------------------------
    await poke('vp_para', 0, 1);
    const thirtyTwo = [...Array(32).keys()].map((i) => 48 + i);
    const p0 = await stats();
    let joinAt = 0;
    const x32 = await capture('para32', async () => {
      await notes(thirtyTwo.slice(0, 16), true);
      await ui.settle(300, 'the first 16 notes sound');
      joinAt = Math.round(0.3 * RATE);
      await notes(thirtyTwo.slice(16), true);
      await ui.settle(1300, 'the 32 notes sound');
    });
    const pair = await bytes('vp_pair', 16);
    const cycles32 = await dspCycles();
    const t32 = tones(x32, thirtyTwo);
    const p1 = await stats();
    const hows = (await log()).slice(-16).map((l) => l.how);
    const steady32 = maxStep(x32, x32.length - RATE, x32.length);
    const join32 = maxStep(x32, joinAt, joinAt + Math.round(0.2 * RATE));
    const peak32 = Math.max(...Array.from(x32.subarray(x32.length - RATE)).map(Math.abs));
    report.para = { pair, hows, tones: t32, cycles: cycles32 - fresh, total: cycles32, steals: p1[1]! - p0[1]!, steady32, join32, peak32 };
    const whyP = JSON.stringify(report.para);
    expect(pair, `every voice carries a second note: ${whyP}`).toEqual(Array(16).fill(1));
    expect(hows, `notes 17 to 32 are second notes: ${whyP}`).toEqual(Array(16).fill(3));
    expect(p1[1], `no steal: ${whyP}`).toBe(p0[1]);
    for (const t of t32) expect(t.on, `note ${t.n} sounds at its pitch: ${whyP}`).toBeGreaterThan(3 * t.side + 1e-4);
    expect(join32, `no click when the second notes join: ${whyP}`).toBeLessThan(1.3 * steady32 + 0.002);
    expect(peak32, `no clipping: ${whyP}`).toBeLessThan(0.99);
    expect(cycles32, `32 notes keep 10 % of the block: ${whyP}`).toBeLessThan(0.9 * BUDGET);
    // a 33rd note steals (Nina: the oldest held note; none releases)
    await notes([80], true);
    await ui.settle(100, 'the 33rd note');
    expect((await stats())[1], 'the 33rd note steals').toBe(p1[1]! + 1);
    await notes([...thirtyTwo, 80], false);
    await ui.settle(1500, 'everything releases');
    expect(await bytes('vp_gate', 16), 'nothing held after PARA').toEqual(Array(16).fill(0));
    // a second note ends with its voice's release tail (the DSP's amp envelope below -60 dB)
    let pairs = await bytes('vp_pair', 16);
    for (let i = 0; i < 40 && pairs.some((p) => p); i++) {
      await ui.settle(250, 'the release tails end');
      pairs = await bytes('vp_pair', 16);
    }
    expect(pairs, 'no second note left after the release tails').toEqual(Array(16).fill(0));

    // ---- ANALOG 127: the run-time machine's fine pitch is in its pitch word, a few hundredths of a semitone --------------------------------
    await poke('vp_para', 0, 0);
    await poke('vp_analog', 0, 127);
    const four = [60, 64, 67, 71];
    const xa = await capture('analog', async () => {
      await notes(four, true);
      await ui.settle(1200, 'the chord sounds');
    });
    const wordsA = (await pitchWords()).filter((w, k) => k < 16 && w > 0x3000 && w < 0x4800);
    const offsets = four.map((n) => {
      const w = wordsA.reduce((best, x) => (Math.abs(x - (n << 8)) < Math.abs(best - (n << 8)) ? x : best), 0);
      return w - (n << 8);
    });
    const ta = tones(xa, four);
    report.analog = { offsets, tones: ta };
    const whyA = JSON.stringify(report.analog);
    expect(offsets.every((d) => Math.abs(d) <= 32), `ANALOG offsets stay within 12.5 cents (the profile: 10 cents, the key tracking and the drift): ${whyA}`).toBe(true);
    expect(offsets.some((d) => d !== 0), `ANALOG moves at least one note: ${whyA}`).toBe(true);
    for (const t of ta) expect(t.on, `ANALOG note ${t.n} sounds at its pitch: ${whyA}`).toBeGreaterThan(3 * t.side + 1e-4);
    await notes(four, false);
    await poke('vp_analog', 0, 0);
    await poke('vp_voices', 0, 1);
    await ui.settle(800, 'the release');

    report.dsp = { fresh, sixteenVoices: cycles16, thirtyTwoNotes: cycles32, budget: BUDGET };
    record(artifacts, 'wave-pool', report);
    writeFileSync(path.join(shots, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    console.info(`wave-pool: DSP cycles idle ${fresh.toFixed(0)}, 16 voices ${cycles16.toFixed(0)}, 32 notes ${cycles32.toFixed(0)} of ${BUDGET.toFixed(0)}`);
    await session.expectNoFault('wave pool');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
