import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, captureNote, peak, selectDynamicMachine, trackApi, until, wav, sampOff, unitsTo } from './xfade-support.ts';

// jrs/xfade's time stretch in the device-test image on the DT2 1.17 emulator. The sample is 8 hits 125 ms apart (bursts of a 2.5 kHz
// sine with a sharp attack). What only the firmware shows: the stretch on the track's real voice (the adapter's pitch and parameter
// words, the pool's PCM in the DSP's memory) keeps every hit, on time and with its attack, at SPEED about +32 and -16; and the DSP's
// block handler with 16 voices and 32 PARA notes that all stretch keeps 10 % of the block. The stretch itself (the splices, the
// search, the detector) is checked on the rig against the model (tests/rig/xfade.toml). Captures and the report: out/runs/xfade-stretch/.
const FOLDER = 'xfadestr';
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler
const BUDGET = 1e9 / 1500;
const HITS = 8;
const SPACING = 6000;

/** The frames where a hit starts: the level reaches half the capture's peak, more than 1000 frames after it last did (a hit's
 * tail is below that from 350 frames on). */
function onsets(x: Float32Array, from: number): number[] {
  const top = peak(x, from, x.length);
  const out: number[] = [];
  let last = -Infinity;
  for (let i = Math.max(0, from); i < x.length; i++) {
    if (Math.abs(x[i]!) < 0.5 * top) continue;
    if (i - last > 1000) out.push(i);
    last = i;
  }
  return out;
}

runtimeTests(
  'XFADE time stretch on the device: every hit of a break once, on time, with its attack; 32 stretching notes inside the DSP block',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-stretch');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['vp_voices', 'vp_para']);
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/xfade-stretch');
    mkdirSync(shots, { recursive: true });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const hits = wav((HITS * SPACING) / RATE, [2500, 2500], (n) => Math.exp(-(n % SPACING) / 500));
    await backend.put(FOLDER, prepareUpload(sample, 'hits.wav', hits));
    expect(await api.select(`/${FOLDER}/hits`, 0), 'the hits take entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);

    /** Turns SPEED (knob G, Sound word 33, a fine parameter: a turn moves it by fractions of a unit) to within 2 of `value` knob units;
     * returns the stretch's rate, 2^((word - 0x4000) / 8192). */
    const speed = async (value: number): Promise<number> => {
      let d = 8;
      for (let i = 0; i < 200; i++) {
        d = unitsTo(await mem.soundParam(0, 33), value, d, true);
        if (Math.abs(d) <= 2) break;
        await session.client.inputTurn(encoder('ENC G'), Math.max(-8, Math.min(8, d)));
        await ui.settle(120, 'the firmware takes the turn');
      }
      const word = await mem.soundParam(0, 33);
      expect(Math.abs((word >> 8) - value), `SPEED reaches ${value}`).toBeLessThanOrEqual(2);
      return 2 ** ((word - 0x4000) / 8192);
    };
    /** One note (FWD, the whole sample) at the current SPEED: where its hits start (frames from the first) and their peaks. */
    const play = async (name: string, rate: number) => {
      const frames = Math.round((HITS * SPACING) / rate);
      const c = await captureNote(runtime, path.join(shots, `device-${name}.wav`), async (clock) => {
        await until(clock, (await clock()) + frames + RATE / 10);
      });
      const at = onsets(c.l, c.pressedAt! - 480);
      return { at: at.map((f) => f - at[0]!), peaks: at.map((f) => peak(c.l, f, f + 96)) };
    };
    const report: Record<string, unknown> = {};

    // ---- the reference (no stretch), then SPEED about +32 and -16: 8 hits, each within 2.5 ms of its time and its attack within 2 dB ----
    await speed(64);
    const plain = await play('plain', 1);
    expect(plain.at.length, `the sample's hits: ${JSON.stringify(plain)}`).toBe(HITS);
    for (const unit of [96, 48]) {
      const rate = await speed(unit);
      const got = await play(`speed-${unit}`, rate);
      const late = got.at.map((f, i) => (f - (i * SPACING) / rate) / (RATE / 1000));
      const attack = got.peaks.map((p, i) => 20 * Math.log10(p / plain.peaks[i]!));
      report[`speed${unit}`] = { rate, hits: got.at.length, late, attack };
      const why = JSON.stringify(report[`speed${unit}`]);
      expect(got.at.length, `no hit missed or doubled: ${why}`).toBe(HITS);
      for (const ms of late) expect(Math.abs(ms), `each hit on time: ${why}`).toBeLessThan(2.5);
      for (const db of attack) expect(db, `each attack kept: ${why}`).toBeGreaterThan(-2);
    }

    // ---- 16 voices and 32 PARA notes in FWD.L, all stretching at about +32: the block handler's worst cycles of 300 reads -----------
    await speed(96);
    for (let i = 0; i < 12 && (await mem.soundParam(0, 26)) >> 8 !== 2; i++) {
      await session.client.inputTurn(encoder('ENC B'), ((await mem.soundParam(0, 26)) >> 8) > 2 ? -4 : 4);
      await ui.settle(200, 'the firmware takes the turn');
    }
    expect((await mem.soundParam(0, 26)) >> 8, 'PLAY is FWD.L').toBe(2);
    const poke = (name: string, v: number) =>
      session.client.call('mem.cf.write', { addr: planSymbol(plan, name), hex: v.toString(16).padStart(2, '0') });
    const worst = async (reads: number): Promise<{ max: number; mean: number }> => {
      let [max, sum] = [0, 0];
      for (let i = 0; i < reads; i++) {
        const c = await mem.cf(REC);
        max = Math.max(max, c);
        sum += c;
        await ui.settle(3, 'the next DSP blocks');
      }
      return { max, mean: sum / reads };
    };
    const notes = async (list: number[], on: boolean) => {
      for (const n of list) {
        if (on) await sendNote(runtime, 1, n, 40);
        else await sendNoteOff(runtime, 1, n);
        await ui.settle(4, 'the next MIDI note in another block');
      }
    };
    const idle = await worst(40);
    // VOICES 16 on track 1 (core/voice-pool reserves; the other tracks DYN to leave room), all 16 bytes in one write
    const voices = (v: number[]) => session.client.call('mem.cf.write', { addr: planSymbol(plan, 'vp_voices'), hex: Buffer.from(v).toString('hex') });
    await voices([16, ...Array(15).fill(0xff)]);
    const sixteen = [...Array(16).keys()].map((i) => 48 + i);
    await notes(sixteen, true);
    const c16 = await worst(300);
    await poke('vp_para', 1);
    await notes(
      sixteen.map((n) => n + 16),
      true,
    );
    const c32 = await worst(300);
    await notes([...sixteen, ...sixteen.map((n) => n + 16)], false);
    await ui.settle(1500, 'everything releases');
    await poke('vp_para', 0);
    await voices(Array(16).fill(1));
    report.dsp = { idle, sixteenVoices: c16, thirtyTwoNotes: c32, budget: BUDGET };
    const whyD = JSON.stringify(report.dsp);
    expect(c16.mean, `16 voices stretch (more than idle): ${whyD}`).toBeGreaterThan(idle.mean);
    expect(c32.max, `32 stretching notes keep 10 % of the block: ${whyD}`).toBeLessThan(0.9 * BUDGET);

    record(artifacts, 'xfade-stretch', report);
    writeFileSync(path.join(shots, 'device-report.json'), `${JSON.stringify(report, null, 2)}\n`);
    console.info(
      `xfade-stretch: DSP cycles idle ${idle.max.toFixed(0)}, 16 stretching voices ${c16.max.toFixed(0)}, 32 notes ${c32.max.toFixed(0)} (worst of 300 reads) of ${BUDGET.toFixed(0)}`,
    );
    await session.expectNoFault('xfade stretch');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
