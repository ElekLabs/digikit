import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, repoRoot, type Device } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, captureNote, peak, sampOff, selectDynamicMachine, trackApi, until, wav } from './xfade-support.ts';

// jrs/xfade's bar lengths at the ends of their range, 0.125x and 8x (src/dsp/speed.inc), against the old ends 0.25x and 4x, on the DT2 1.17
// emulator's track voice. The sample is 16 hits 125 ms apart (bursts of a 2.5 kHz sine with a sharp attack). The tempo (the clock's word) and LEN
// set the factor; FUNC + G takes SPEED to the bar length. What only the firmware shows: the synced factor from the tempo word and the region on
// the DSP, the stretch on the track's voice, and the block handler's cycles. Each case: every hit once, on time (from the first) and with its attack,
// no sample step above the sine's at its level (a click), and the worst block with one stretching voice and with 16. Report: out/runs/xfade-ends/.
const FOLDER = 'xfadeend';
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler
const BUDGET = 1e9 / 1500;
const HITS = 16;
const SPACING = 6000;
const HZ = 2500;
const SYNC = 122; // XFADE_SPEED_SYNC: codes 0 .. 5 are 8, 4, 2, 1, 1/2, 1/4 bars
const bar = (code: number) => (SYNC + code) << 8;
const W = { play: 26, len: 32, speed: 33 }; // the Sound words of knobs B, F and G
/** Bound of 4-detent FUNC events to reach a bar length. */
const MAX_EVENTS = 40;
/** Thresholds: the stretch test's (tests/stretch.device.test.ts) and the rig's click bound (rig_refs_gen.py). Without an onset map the detector
 * places a hit at the start of its 64-frame hop: up to a hop early, 64 / rate output samples (5.3 ms at 0.25x, 10.7 ms at 0.125x); the bound is
 * the larger of the two. */
const LATE_MS = 2.5;
const HOP = 64;
const lateBound = (rate: number) => Math.max(LATE_MS, HOP / rate / (RATE / 1000));
const ATTACK_DB = -2;
const CLICK = 1.5;

/** The frames where a hit starts: the level reaches half the capture's peak, more than `gap` frames after it last did. */
function onsets(x: Float32Array, from: number, gap: number): number[] {
  const top = peak(x, from, x.length);
  const out: number[] = [];
  let last = -Infinity;
  for (let i = Math.max(0, from); i < x.length; i++) {
    if (Math.abs(x[i]!) < 0.5 * top) continue;
    if (i - last > gap) out.push(i);
    last = i;
  }
  return out;
}

/** The largest sample step against the steepest a 2.5 kHz sine at the local level makes (1 ms windows; level: the peak of the 3 ms around). */
function clickRatio(x: Float32Array, from: number): number {
  const top = peak(x, from, x.length);
  const sine = (2 * Math.PI * HZ) / RATE;
  let worst = 0;
  for (let i = Math.max(1, from); i + 48 < x.length; i += 48) {
    const level = peak(x, i - 48, i + 96);
    if (level < 0.02 * top) continue;
    let step = 0;
    for (let k = i; k < i + 48; k++) step = Math.max(step, Math.abs(x[k]! - x[k - 1]!));
    worst = Math.max(worst, step / (level * sine));
  }
  return worst;
}

interface Case {
  name: string;
  bpm: number; // the clock's word is bpm x 120
  len: number; // LEN unit (the region is LEN / 127 of the 2 s sample from STRT 0)
  code: number; // the bar length
  rate: number; // the factor it gives: region x T / (48000 x 7200 x 2^(5 - code))
}
// 8x: the whole sample (2 s) in 1/4 bar at 240 BPM; 0.125x: the region of LEN 64 (48378 frames) in 8 bars at 238.125 BPM (T 28575: exactly 0.125)
const CASES: Case[] = [
  { name: 'x4', bpm: 120, len: 127, code: 5, rate: 4 },
  { name: 'x8', bpm: 240, len: 127, code: 5, rate: 8 },
  { name: 'x0.25', bpm: 240, len: 127, code: 0, rate: 0.25 },
  { name: 'x0.125', bpm: 28575 / 120, len: 64, code: 0, rate: 0.125 },
];

runtimeTests(
  'XFADE bar lengths at 0.125x and 8x (and the old ends): every hit once, on time, with its attack, no click; the DSP block with 1 and 16 voices',
  async (runtime) => {
    const { session, dk } = runtime;
    const c = session.client;
    const d = session.options.device as Device;
    const anchor = (name: string) => portAnchorAddress(d, FIRMWARE[d], name);
    const artifacts = liveArtifacts(session, 'xfade-ends');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['vp_voices']);
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/xfade-ends');
    mkdirSync(shots, { recursive: true });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const hits = wav((HITS * SPACING) / RATE, [HZ, HZ], (n) => Math.exp(-(n % SPACING) / 500));
    await backend.put(FOLDER, prepareUpload(sample, 'hits.wav', hits));
    expect(await api.select(`/${FOLDER}/hits`, 0), 'the hits take entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);

    // the clock's tempo word (BPM x 120, through the operand of its writer), as tests/speed.device.test.ts sets it
    const tempoAt = (await c.memPeek(anchor('cf.seq.data.tempo_operand')))! >>> 0;
    const setTempo = async (bpm: number) => {
      await c.call('mem.cf.write', { addr: tempoAt, hex: Math.round(bpm * 120).toString(16).padStart(8, '0') });
      await ui.settle(300, 'the module sends the tempo page word (20 ms tick) and the DSP takes it');
    };
    const word = async (w: number) => (await mem.soundParam(0, w)) & 0xffff;
    /** `enc` one event at a time toward whole unit `unit` of its Sound word. */
    const knobTo = async (enc: string, w: number, unit: number) => {
      for (let i = 0; i < 200 && (await word(w)) >> 8 !== unit; i++) {
        const d = unit - ((await word(w)) >> 8);
        const step = Math.abs(d) > 2 ? 4 * Math.sign(d) : Math.sign(d); // the stock filter swallows lone counts of an idle knob
        await bounded(() => c.inputTurn(encoder(enc), step));
        await ui.settle(120, 'the firmware takes the turn');
      }
      expect((await word(w)) >> 8, `${enc} reaches ${unit}`).toBe(unit);
    };
    /** FUNC + G (the bar lengths in speed order; src/speed_sweep.c) until SPEED holds bar length `code`: up for the fast end, down for the slow. */
    const funcTo = async (code: number) => {
      await c.inputButton(button('FUNC'), true);
      await ui.settle(100);
      const dir = code >= 3 ? 1 : -1;
      await bounded(() => c.inputTurn(encoder('ENC G'), dir)); // the FUNC lead-in: writes nothing
      await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
      const seen: number[] = [];
      for (let i = 0; i < MAX_EVENTS && (await word(W.speed)) !== bar(code); i++) {
        await bounded(() => c.inputTurn(encoder('ENC G'), 4 * dir));
        await ui.settle(150, 'the gap between encoder events');
        seen.push(await word(W.speed));
      }
      await c.inputButton(button('FUNC'), false);
      await ui.settle(200);
      expect(await word(W.speed), `FUNC + G reaches bar length ${code}: ${JSON.stringify(seen)}`).toBe(bar(code));
    };
    /** One note (PLAY FWD) over the region at `rate`: its hits (frames from the first) and their attacks, and the click ratio. */
    const play = async (name: string, region: number, rate: number) => {
      const frames = Math.round(region / rate);
      const cap = await captureNote(runtime, path.join(shots, `device-${name}.wav`), async (clock) => {
        await until(clock, (await clock()) + frames + RATE / 10, 240_000);
      });
      const from = cap.pressedAt! - 480;
      const at = onsets(cap.l, from, Math.min(1000, Math.round((0.5 * SPACING) / rate)));
      return {
        at: at.map((f) => f - at[0]!),
        peaks: at.map((f) => peak(cap.l, f, f + 96)),
        click: clickRatio(cap.l, from),
      };
    };
    const worst = async (reads: number) => {
      let [max, sum] = [0, 0];
      for (let i = 0; i < reads; i++) {
        const v = await mem.cf(REC);
        max = Math.max(max, v);
        sum += v;
        await ui.settle(3, 'the next DSP blocks');
      }
      return { max, mean: sum / reads };
    };
    const voices = (v: number[]) => c.call('mem.cf.write', { addr: planSymbol(plan, 'vp_voices'), hex: Buffer.from(v).toString('hex') });
    const notes = async (list: number[], on: boolean) => {
      for (const n of list) {
        if (on) await sendNote(runtime, 1, n, 40);
        else await sendNoteOff(runtime, 1, n);
        await ui.settle(4, 'the next MIDI note in another block');
      }
    };

    // the reference: SPEED 0 (the plain reader), the first hit's attack
    expect(await word(W.speed), 'SPEED starts at 0').toBe(64 << 8);
    const plain = await play('plain', HITS * SPACING, 1);
    expect(plain.at.length, `the sample's hits: ${JSON.stringify(plain.at)}`).toBe(HITS);
    const idle = await worst(40);
    const report: Record<string, unknown> = { plainClick: plain.click, idle };

    for (const k of CASES) {
      await setTempo(k.bpm);
      await knobTo('ENC F', W.len, k.len);
      await funcTo(k.code);
      const region = (HITS * SPACING * k.len * 256) / 0x7f00;
      const got = await play(k.name, region, k.rate);
      const due = [...Array(HITS).keys()].map((i) => (i * SPACING) / k.rate).filter((f) => f * k.rate < region - 1000);
      const late = got.at.slice(0, due.length).map((f, i) => (f - due[i]!) / (RATE / 1000));
      const attack = got.peaks.slice(0, due.length).map((p) => 20 * Math.log10(p / plain.peaks[0]!));
      // the cost: FWD.L over the region, one note, then 16 (VOICES 16 on track 1, the other tracks DYN)
      await knobTo('ENC B', W.play, 2);
      await notes([60], true);
      const one = await worst(150);
      await voices([16, ...Array(15).fill(0xff)]);
      const sixteen = [...Array(15).keys()].map((i) => 61 + i);
      await notes(sixteen, true);
      const many = await worst(150);
      await notes([60, ...sixteen], false);
      await voices(Array(16).fill(1));
      await ui.settle(1500, 'everything releases');
      await knobTo('ENC B', W.play, 3);
      const r = {
        hits: got.at.length,
        due: due.length,
        late: late.map((v) => +v.toFixed(2)),
        attack: attack.map((v) => +v.toFixed(2)),
        click: +got.click.toFixed(3),
        cycles: { one, sixteen: many },
      };
      report[k.name] = r;
      console.info(`xfade-ends ${k.name}: ${JSON.stringify(r)}`);
    }
    await setTempo(120);
    record(artifacts, 'xfade-ends', report);
    writeFileSync(path.join(shots, 'device-report.json'), `${JSON.stringify(report, null, 2)}\n`);
    for (const k of CASES) {
      const r = report[k.name] as { hits: number; due: number; late: number[]; attack: number[]; click: number; cycles: { sixteen: { max: number } } };
      const why = `${k.name}: ${JSON.stringify(r)}`;
      expect(r.hits >= r.due && r.hits <= r.due + 1, `every hit once (the last may be cut by the region's end): ${why}`).toBe(true);
      for (const ms of r.late) expect(Math.abs(ms), `each hit on time (within a detector hop): ${why}`).toBeLessThan(lateBound(k.rate));
      for (const db of r.attack) expect(db, `each attack kept: ${why}`).toBeGreaterThan(ATTACK_DB);
      expect(r.click, `no click: ${why}`).toBeLessThan(CLICK);
      expect(r.cycles.sixteen.max, `16 stretching voices keep 10 % of the block: ${why}`).toBeLessThan(0.9 * BUDGET);
    }
    await session.expectNoFault('xfade ends');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
