import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendCc, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, amplitude, maxStep, readCapture, selectDynamicMachine, trackApi, wav, sampOff } from './xfade-support.ts';

// jrs/xfade in the device-test image with core/voice-pool on the DT2 1.17 emulator: the two notes of a PARA pair (XFADE's `_xfade_note2`) each
// have the track's AMP envelope, stepped by the stock generator in core/voice-pool's DSP and handed to the machines dispatch (the first note's
// gain on the rendered block, the second note's level in note word 3; sdk/dsp/contract/dk_para.inc). The sample is a 440 Hz sine in FWD.L, so a
// note sounds as long as its envelope does. What only the firmware shows: the frame's gate bits, the DSP's envelopes and the sound.
const FOLDER = 'xfadeenv';
const SYMBOLS = ['vp_voices', 'vp_para', 'vp_log', 'vp_log_n', 'vp_gate', 'vp_pair', 'vp_stats'];
const LOW = 48; // the first note: 220 Hz; the second note (60) is 440 Hz
const WIN = 2400; // 50 ms: whole cycles of 220 and 440 Hz
const HOP = 240;
const HOPS = 190; // 950 ms from the onset

runtimeTests(
  'XFADE PARA amp envelopes: a second note follows a single note\'s envelope curve, fades alone when let go, sounds on after the first note',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-para-env');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, SYMBOLS);
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/xfade-para-env');
    mkdirSync(shots, { recursive: true });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'sine.wav', wav(1, [440, 440])));
    expect(await api.select(`/${FOLDER}/sine`, 0), 'the sine takes entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);
    for (let i = 0; i < 12 && (await mem.soundParam(0, 26)) >> 8 !== 2; i++) {
      await session.client.inputTurn(encoder('ENC B'), ((await mem.soundParam(0, 26)) >> 8) > 2 ? -4 : 4);
      await ui.settle(200, 'the firmware takes the turn');
    }
    expect((await mem.soundParam(0, 26)) >> 8, 'PLAY is FWD.L').toBe(2);

    const sym = (n: string) => planSymbol(plan, n);
    const poke = (name: string, i: number, v: number) =>
      session.client.call('mem.cf.write', { addr: sym(name) + i, hex: v.toString(16).padStart(2, '0') });
    const byte = async (name: string, i: number) => ((await mem.words(sym(name) + (i & ~3), 1))[0]! >>> (24 - 8 * (i & 3))) & 0xff;
    const last = async () => {
      const n = await mem.cf(sym('vp_log_n'));
      const w = await mem.words(sym('vp_log') + ((n - 1) % 32) * 8 + 4, 1);
      return { slot: (w[0]! >>> 16) & 0xff, note: (w[0]! >>> 8) & 0xff, how: w[0]! & 0xff };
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
    const hz = (n: number) => 440 * 2 ** ((n - 60) / 12);
    const envelope = (x: Float32Array, f: number) => {
      const out: number[] = [];
      for (let i = 0; i + WIN <= x.length; i += HOP) out.push(amplitude(x, f, i, i + WIN));
      return out;
    };
    /** The envelope from the hop where it first passes a quarter of its peak, as a share of the peak. */
    const shape = (env: number[]) => {
      const top = Math.max(...env);
      const i0 = env.findIndex((v) => v >= 0.25 * top);
      return env.slice(i0, i0 + HOPS).map((v) => v / top);
    };
    /** AMP ATK, DEC, SUS, REL (CC 79, 81, 82, 83) in ADSR mode (CC 87). */
    const adsr = async (atk: number, dec: number, sus: number, rel: number) => {
      for (const [cc, v] of [[79, atk], [81, dec], [82, sus], [83, rel], [87, 127]] as const) await sendCc(runtime, 1, cc, v);
      await ui.settle(200, 'the smoothed values reach the frame');
    };
    const report: Record<string, unknown> = {};

    // ---- the curve of one note 60 on the stock voice, then of the same note as the second note of a voice whose first note is held ------
    await adsr(48, 56, 64, 40);
    const single = await capture('single', async () => {
      await sendNote(runtime, 1, 60, 100);
      await ui.settle(400, 'the note');
      await sendNoteOff(runtime, 1, 60);
      await ui.settle(900, 'its release');
    });
    await ui.settle(1500, 'the tail');
    await poke('vp_para', 0, 1); // PARA TIME, VOICES 1
    await sendNote(runtime, 1, LOW, 100);
    await ui.settle(3500, 'the first note reaches its sustain');
    const k = (await last()).slot;
    const pair = await capture('pair', async () => {
      await ui.settle(100, 'the first note alone');
      await sendNote(runtime, 1, 60, 100);
      await ui.settle(400, 'the note');
      await sendNoteOff(runtime, 1, 60);
      await ui.settle(900, 'its release');
    });
    const how = await last();
    const a = shape(envelope(single, hz(60)));
    const b = shape(envelope(pair, hz(60)));
    const low = envelope(pair, hz(LOW));
    const diff = Math.max(...a.map((v, i) => Math.abs(v - (b[i] ?? 0))));
    const lowHeld = Math.min(...low.slice(10)) / Math.max(...low);
    const join = Math.round(0.1 * RATE);
    const clicks = { steady: maxStep(pair, 480, join - 480), join: maxStep(pair, join - 480, join + 4800), leave: maxStep(pair, join + 0.4 * RATE - 2400, join + 0.4 * RATE + 4800) };
    report.curve = { how, diff, a: a.filter((_, i) => i % 10 === 0), b: b.filter((_, i) => i % 10 === 0), lowHeld, clicks, gate: await byte('vp_gate', k) };
    console.info(`xfade-para-env: curve ${JSON.stringify(report.curve)}`);
    expect(how.how, 'the note pairs').toBe(3);
    expect(how.slot, "onto the first note's voice").toBe(k);
    expect(a.length, "the single note's curve").toBe(HOPS);
    expect(diff, "the second note follows the single note's envelope curve (share of the peak, 950 ms)").toBeLessThan(0.05);
    expect(b.at(-1)!, 'the second note fades on its own').toBeLessThan(0.15);
    expect(lowHeld, 'the first note keeps sounding while the second fades').toBeGreaterThan(0.85);
    expect(await byte('vp_gate', k), 'the voice is still held by the first note').toBe(1);
    expect(clicks.join, 'no click when the second note joins').toBeLessThan(clicks.steady * 2 + 0.002);
    expect(clicks.leave, 'no click when the second note is let go').toBeLessThan(clicks.steady * 2 + 0.002);

    // ---- the second note held after the first is let go: the first fades with its own release, the second sounds on --------------------
    await adsr(0, 56, 100, 24);
    let waited = 0;
    while ((await byte('vp_pair', k)) && waited++ < 60) await ui.settle(50, "the second note's place is free");
    expect(await byte('vp_pair', k), 'the second note ended with its own release').toBe(0);
    await sendNote(runtime, 1, 64, 100);
    await ui.settle(300, 'both notes at their sustain');
    expect((await last()).how, 'the next note pairs').toBe(3);
    const held = await capture('held', async () => {
      await ui.settle(200, 'both notes');
      await sendNoteOff(runtime, 1, LOW);
      await ui.settle(1200, 'the first note let go');
    });
    const gateHeld = await byte('vp_gate', k);
    const e1 = envelope(held, hz(LOW));
    const e2 = envelope(held, hz(64));
    const off = Math.round(0.2 * RATE);
    const heldClicks = { steady: maxStep(held, 480, off - 480), off: maxStep(held, off - 480, off + 9600) };
    await sendNoteOff(runtime, 1, 64);
    let tail = 0;
    while (((await byte('vp_pair', k)) || (await byte('vp_gate', k))) && tail++ < 60) await ui.settle(50, "the second note's release");
    report.held = { gateHeld, lowLeft: e1.at(-1)! / e1[0]!, highLeft: Math.min(...e2) / e2[0]!, heldClicks, tail, gate: await byte('vp_gate', k), pair: await byte('vp_pair', k) };
    console.info(`xfade-para-env: held ${JSON.stringify(report.held)}`);
    expect(gateHeld, 'the voice is held by the second note').toBe(1);
    expect(e1.at(-1)! / e1[0]!, 'the first note has faded with its own release').toBeLessThan(0.05);
    expect(Math.min(...e2) / e2[0]!, 'the second note sounds on at its level').toBeGreaterThan(0.85);
    expect(heldClicks.off, 'no click when the first note is let go').toBeLessThan(heldClicks.steady * 2 + 0.002);
    expect(await byte('vp_gate', k), 'the voice is let go with the second note').toBe(0);
    expect(await byte('vp_pair', k), 'the second note has ended').toBe(0);

    await poke('vp_para', 0, 0);
    record(artifacts, 'xfade-para-env', report);
    writeFileSync(path.join(shots, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    await session.expectNoFault('xfade para env');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
