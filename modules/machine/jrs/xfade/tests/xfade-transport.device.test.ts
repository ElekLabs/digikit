import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, amplitude, peak, readCapture, selectDynamicMachine, trackApi, wav, sampOff, unitsTo } from './xfade-support.ts';

// jrs/xfade in the device-test image (patch set `devtest`) on the DT2 1.17 emulator: a looping track (PLAY FWD.L, a trig on step 1) plays
// after every STOP and PLAY of the transport, on VOICES 1 and on the voice pool (VOICES 4). What only the firmware shows: the sequencer's
// trig after a stop, the stock voice reset on STOP and the machines dispatch's note-on detection.
const FOLDER = 'xfadetr';
// PLAY (ms), the wait after STOP (ms) and the STOP presses of each cycle (two: the hard stop); a long run plays past the pattern's end
const CYCLES = [
  [1200, 800, 1],
  [2600, 800, 1],
  [1200, 3000, 1],
  [2600, 3000, 2],
  [1200, 60, 1],
  [1200, 150, 2],
] as const;

runtimeTests(
  'XFADE loops sound again after STOP and PLAY (VOICES 1 and the pool)',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-transport');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['vp_voices', 'vp_para', 'vp_analog', 'dj_on']);
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'a.wav', wav(3, (n) => (n < 0.3 * RATE ? [440, 440] : [880, 880]))));
    expect(await api.select(`/${FOLDER}/a`, 0), 'the sample takes pool entry 0').toBe(0);
    expect((await api.settle(0)).state, 'the entry is ready').toBe(3);

    /** Turns knob `name` until the track's Sound word `index` (25 + the knob slot) is `value` knob units. SPEED turns in fine steps (dk_param_fine):
     * a slow event moves it a fraction of a unit, so the bound is that of SPEED. */
    const set = async (name: string, index: number, value: number): Promise<void> => {
      let d = 8;
      for (let i = 0; i < 240; i++) {
        d = unitsTo(await mem.soundParam(0, index), value, d, index === 33);
        if (Math.abs(d) <= 2) return; // small turns move the stored value by steps of 2 or not at all: close enough
        await session.client.inputTurn(encoder(name), Math.max(-8, Math.min(8, d)));
        await ui.settle(120, 'the firmware takes the turn');
      }
      expect(Math.abs(((await mem.soundParam(0, index)) >> 8) - value), `${name} reaches ${value}`).toBeLessThanOrEqual(2);
    };
    // a trig on step 1 (grid recording)
    await ui.tap('RECORD', 400);
    await ui.tap('TRIG 1', 200);
    await ui.tap('RECORD', 400);

    const shots = path.join(repoRoot(), 'out/runs/xfade-transport');
    mkdirSync(shots, { recursive: true });
    /** PLAY, `playMs`, STOP `stops` times, `stopMs`: the level of the loop (0.4 .. 1.1 s after the onset) and the head ratio. */
    /** The 440 Hz head against the 880 Hz body in the first 0.2 s from `at`: above 1 when the note started from its first frame. */
    const head = (l: Float32Array, at: number) => {
      const to = at + Math.round(0.2 * RATE);
      return amplitude(l, 440, at, to) / (amplitude(l, 880, at, to) + 1e-6);
    };
    const cycle = async (name: string, playMs: number, stopMs: number, stops: number): Promise<{ level: number; head: number }> => {
      const file = path.join(shots, `${name}.wav`);
      await session.client.call('pcm.tap', { action: 'start' });
      await session.client.call('pcm.tap', { action: 'capture', path: file });
      try {
        await ui.tap('PLAY', 50);
        await ui.settle(playMs, 'the pattern plays');
        for (let i = 0; i < stops; i++) await ui.tap('STOP', 50);
        await ui.settle(stopMs, 'stopped');
      } finally {
        await session.client.call('pcm.tap', { action: 'capture_stop' });
      }
      const l = readCapture(file).l;
      const on = l.findIndex((v) => Math.abs(v) > 0.002);
      if (on < 0) return { level: 0, head: 0 };
      const early = peak(l, on + Math.round(0.4 * RATE), on + Math.round(1.1 * RATE));
      // a long run plays past the pattern's end: step 1 trigs again (the retrig of a looping voice), from the first frame
      const level = playMs > 2200 ? Math.min(early, peak(l, on + Math.round(2.2 * RATE), on + Math.round(2.5 * RATE))) : early;
      return { level, head: playMs > 2200 ? Math.min(head(l, on), head(l, on + 2 * RATE)) : head(l, on) };
    };
    const report: Record<string, { level: number; head: number }[]> = {};
    // PLAY (B, word 26): 1 REV.L, 2 FWD.L; XFD (C, word 27); SPEED (G, word 33, 64 is no stretch)
    const cases: { name: string; play: number; xfd: number; speed: number; voices: number; para?: number; analog?: number; jump?: number }[] = [
      { name: 'fwdl', play: 2, xfd: 0, speed: 64, voices: 1 },
      { name: 'fwdl-xfd', play: 2, xfd: 64, speed: 64, voices: 1 },
      { name: 'revl-xfd', play: 1, xfd: 64, speed: 64, voices: 1 },
      { name: 'stretch', play: 2, xfd: 0, speed: 80, voices: 1 },
      { name: 'pool-fwdl-xfd', play: 2, xfd: 64, speed: 64, voices: 4 },
      { name: 'pool-revl', play: 1, xfd: 0, speed: 64, voices: 4 },
      // the device-test settings together: VOICES DYN (every track), PARA TIME, ANALOG 127, DIRECT JUMP on
      { name: 'pool-para-analog-jump', play: 2, xfd: 64, speed: 64, voices: 16, para: 1, analog: 127, jump: 1 },
    ];
    const poke = (name: string, v: number) => session.client.call('mem.cf.write', { addr: planSymbol(plan, name), hex: v.toString(16).padStart(2, '0') });
    for (const c of cases) {
      // VOICES (core/voice-pool): 1 everywhere (stock), or for a pool case every track DYN: one shared pool, as the old counts were (the project's
      // other tracks play their trigs too, so none may lose its voice to a reservation)
      const v = Array(16).fill(c.voices > 1 ? 0xff : 1);
      await session.client.call('mem.cf.write', { addr: planSymbol(plan, 'vp_voices'), hex: Buffer.from(v).toString('hex') });
      await poke('vp_para', c.para ?? 0);
      await poke('vp_analog', c.analog ?? 0);
      await poke('dj_on', c.jump ?? 0);
      await set('ENC B', 26, c.play);
      if (c.xfd) await set('ENC C', 27, c.xfd);
      else for (let i = 0; i < 4; i++) await session.client.inputTurn(encoder('ENC C'), -32); // to 0 (the knob stops there)
      await ui.settle(200);
      await set('ENC G', 33, c.speed);
      const levels: { level: number; head: number }[] = [];
      for (const [i, [playMs, stopMs, stops]] of CYCLES.entries()) {
        const r = await cycle(`${c.name}-${i}`, playMs, stopMs, stops);
        // the head is the note's first frame only forward and without the stretch's splices
        // (a short stop leaves the release tail at the capture's start, where the onset is looked for)
        levels.push(c.play === 2 && c.speed === 64 && stopMs >= 800 ? r : { ...r, head: Infinity });
      }
      report[c.name] = levels;
    }
    record(artifacts, 'xfade-transport', report);
    writeFileSync(path.join(shots, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    const why = JSON.stringify(report);
    for (const [k, levels] of Object.entries(report))
      for (const [i, v] of levels.entries()) {
        expect(v.level, `${k}, PLAY ${i + 1}: the loop sounds: ${why}`).toBeGreaterThan(0.01);
        expect(v.head, `${k}, PLAY ${i + 1}: the note starts from the first frame: ${why}`).toBeGreaterThan(3);
      }
    await session.expectNoFault('xfade transport');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
