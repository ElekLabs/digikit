import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, oledPng, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, type Capture, captureNote, peak, readCapture, selectDynamicMachine, trackApi, until } from './wave-support.ts';

// jrs/wave on the DT2 1.17 emulator. What only the firmware shows: the two pages and the TBL list on the panel, dk_param_set from the list, the
// table tools (GEN, CONVERT) reading the pool, writing WAVE/<name> to the +Drive and loading it, the track's words reaching the DSP from a knob,
// an LFO and a p-lock while a note sounds, and the DSP's cycles for one voice. The frames are written to out/runs/wave/.
const FOLDER = 'wavetest';
const MIP_FRAME = 12256; // WAVE_MIP_FRAME of src/wave_params.h
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler (finding 125; what core/health reads)

/** A mono PCM16 48 kHz WAV of `samples`. */
function wav(samples: number[]): Uint8Array {
  const pcm = Buffer.alloc(samples.length * 2);
  samples.forEach((v, i) => pcm.writeInt16LE(Math.max(-32768, Math.min(32767, Math.round(v))), i * 2));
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

/** A standard wavetable file: 16 frames of 2048 samples, a saw of 2 + 4 j harmonics in frame j, at 12000. */
const standardTable = (): number[] =>
  Array.from({ length: 16 * 2048 }, (_, n) => {
    const [j, i] = [Math.floor(n / 2048), n % 2048];
    let v = 0;
    for (let h = 1; h <= 2 + 4 * j; h++) v += Math.sin((2 * Math.PI * h * i) / 2048) / h;
    return 12000 * v;
  });

/** A played note as a sampler would hold it: 1.5 s of a 196 Hz tone (G3) with six harmonics that die away at different rates. */
const pluck = (): number[] =>
  Array.from({ length: 72000 }, (_, n) => {
    const t = n / RATE;
    let v = 0;
    for (let h = 1; h <= 6; h++) v += (Math.exp(-t * (0.8 + 1.1 * h)) * Math.sin(2 * Math.PI * 196 * h * t + h)) / h;
    return 14000 * v;
  });

/** Hann-windowed amplitude of the component at `hz`. */
function amplitude(x: Float32Array, hz: number, from: number, to: number): number {
  let [re, im, ws] = [0, 0, 0];
  for (let i = from; i < to; i++) {
    const w = 0.5 - 0.5 * Math.cos((2 * Math.PI * (i - from)) / (to - from));
    re += w * x[i]! * Math.cos((2 * Math.PI * hz * i) / RATE);
    im += w * x[i]! * Math.sin((2 * Math.PI * hz * i) / RATE);
    ws += w;
  }
  return (2 * Math.hypot(re, im)) / ws;
}

/** The pitch of a steady tone: the period that correlates best between 50 Hz and 2 kHz, refined by a parabola. */
function pitch(x: Float32Array, from: number): number {
  const n = 8192;
  const corr = (lag: number): number => {
    let s = 0;
    for (let i = 0; i < n; i++) s += x[from + i]! * x[from + i + lag]!;
    return s;
  };
  let [best, at] = [-Infinity, 0];
  for (let lag = 24; lag <= 960; lag++) {
    const c = corr(lag);
    if (c > best * 1.02 || (c > best && lag < at + 4)) [best, at] = [c, lag];
  }
  const [a, b, c] = [corr(at - 1), corr(at), corr(at + 1)];
  return RATE / (at + (0.5 * (a - c)) / (a - 2 * b + c));
}

/** Holds the note for `seconds` from the key press. */
const hold =
  (seconds: number) =>
  async (clock: Parameters<typeof until>[0]): Promise<void> => {
    const t0 = await clock();
    await until(clock, t0 + seconds * RATE);
  };

const largestStep = (x: Float32Array, from: number, to: number): number => {
  let m = 0;
  for (let i = from + 1; i < to; i++) m = Math.max(m, Math.abs(x[i]! - x[i - 1]!));
  return m;
};

runtimeTests(
  'WAVE: pages, the TBL list, the table tools, the words at the DSP and the cost of a voice',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'wave');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/wave', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['_dv_params']);
    await selectDynamicMachine(runtime, artifacts);
    await ui.settle(2500);

    const shots = path.join(repoRoot(), 'out/runs/wave');
    mkdirSync(shots, { recursive: true });
    const view = async (name?: string) => {
      const fb = await session.client.framebufferGet({ data: true, hash: true });
      if (name) writeFileSync(path.join(shots, `${name}.png`), oledPng(Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'))));
      return fb.sha256 ?? '';
    };
    const report: Record<string, unknown> = {};
    /** `counts` of knob `name` ('ENC B') in `events` events 60 emulated ms apart. A page-local control gets the counts as detents; a
     * parameter knob moves by less (the firmware's own scaling), so `set` reads the value back. */
    const turn = async (name: string, events: number, counts = 1): Promise<void> => {
      for (let i = 0; i < Math.abs(events); i++) {
        await session.client.inputTurn(encoder(name), counts * Math.sign(events));
        await ui.settle(60, 'the firmware takes the turn');
      }
      await ui.settle(200);
    };
    /** The knob of a word and the index of its stored value in the track's Sound words (read from the emulator: TUNE 25, POS A 26, POS B 27,
     * BLND 31, WARP 32, DET 33, TBL 34). */
    const KNOB = { posA: ['ENC B', 26], posB: ['ENC C', 27], blend: ['ENC E', 31], warp: ['ENC F', 32] } as const;
    /** The SRC page shown: 1 the knob page, 2 the table and envelope page (whose B, C, E and F are page-local controls, not the words). */
    let page = 1;
    const src = async (): Promise<void> => {
      await ui.tap('SRC', 600);
      page = page === 1 ? 2 : 1;
    };
    /** Turns a parameter knob on page 1 until the track's stored value (the Sound word 25 + slot, finding 64) is `value` knob units. */
    const set = async (knob: keyof typeof KNOB, value: number, track = 0): Promise<void> => {
      const back = page === 2;
      if (back) await src();
      try {
        await setOnPage1(knob, value, track);
      } finally {
        if (back) await src();
      }
    };
    const setOnPage1 = async (knob: keyof typeof KNOB, value: number, track: number): Promise<void> => {
      const [name, index] = KNOB[knob];
      for (let i = 0; i < 12; i++) {
        const now = (await mem.soundParam(track, index)) >> 8;
        if (now === value) return;
        await turn(name, value - now, 4);
      }
      expect((await mem.soundParam(track, index)) >> 8, `${knob} reaches ${value}`).toBe(value);
    };
    /** The six parameter words of track 1 at the DSP (`_dv_params`), valid while a voice renders. */
    const words = async (): Promise<number[]> => {
      const peek = await mem.dsp(planSymbol(plan, '_dv_params'), 24);
      const b = Buffer.from(peek.hex, 'hex');
      return [0, 1, 2, 3, 4, 5].map((i) => b.readUInt32LE(4 * i));
    };
    const dspCycles = async (n = 40): Promise<number> => {
      let sum = 0;
      for (let i = 0; i < n; i++) {
        sum += await mem.cf(REC);
        await ui.settle(5, 'the next DSP blocks');
      }
      return sum / n;
    };
    const note = (name: string, during: Parameters<typeof captureNote>[2]): Promise<Capture> =>
      captureNote(runtime, path.join(shots, `${name}.wav`), during);
    /** Waits until pool entry `slot` holds a table of `frames` frames with mips, loaded after `token`. */
    const built = async (slot: number, frames: number, token: number): Promise<number> => {
      let s = await api.status(slot);
      for (let i = 0; i < 3000 && !(s.state === 3 && s.token !== token && s.frames === frames * MIP_FRAME); i++) {
        await ui.settle(100, 'the table job runs (read, build, write, load)');
        s = await api.status(slot);
      }
      if (s.frames !== frames * MIP_FRAME) await view(`job-${slot}-not-done`);
      expect([s.state, s.frames], `entry ${slot} holds a table of ${frames} frames with mips`).toEqual([3, frames * MIP_FRAME]);
      return s.token;
    };
    /** Reads while TRIG 1 holds a voice (the DSP's copy of the words is rewritten only while a voice renders). */
    const held = async <T>(read: () => Promise<T>): Promise<T> => {
      await session.client.inputButton(button('TRIG 1'), true);
      try {
        await ui.settle(300);
        return await read();
      } finally {
        await session.client.inputButton(button('TRIG 1'), false);
        await ui.settle(300);
      }
    };
    /** The tools popup of the TBL list for `row` (0 = 1A): `item` 0 GEN, 1 CONVERT. */
    const tool = async (row: number, item: number, shot?: string): Promise<void> => {
      await ui.tap('PUSH D', 600);
      for (let i = 0; i < 16; i++) await ui.tap('UP', 60);
      for (let i = 0; i < row; i++) await ui.tap('DOWN', 60);
      if (shot) await view(`${shot}-list`);
      await ui.tap('RIGHT', 600);
      if (shot) await view(`${shot}-tools`);
      for (let i = 0; i < item; i++) await ui.tap('DOWN', 150);
      await ui.tap('YES', 600);
    };

    // ---- the files: a standard wavetable in entry 0 (pair 1, table A), a played note in entry 1 (table B) -----------------------------
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'std16.wav', wav(standardTable())));
    await backend.put(FOLDER, prepareUpload(sample, 'pluck.wav', wav(pluck())));
    expect(await api.select(`/${FOLDER}/std16`, 0), 'the wavetable takes pool entry 0').toBe(0);
    const raw = await api.settle(0);
    expect([raw.state, raw.frames], 'entry 0 is ready, 16 raw frames').toEqual([3, 16 * 2048]);

    // ---- the pages --------------------------------------------------------------------------------------------------------------------
    const page1 = await view('page1');
    await src();
    const page2 = await view('page2-raw');
    expect(page2, 'SRC again shows page 2').not.toBe(page1);
    await set('posA', 20);
    await set('blend', 30);
    await set('warp', 76);
    expect(await view('page2-moved'), 'POS A, BLND and WARP redraw the plots').not.toBe(page2);
    await set('posA', 0);
    await set('blend', 0);
    await set('warp', 64);

    const fresh = await dspCycles(); // no voice of the machine has run yet
    // ---- a raw table plays: the note of TRIG 1 at the pitch of its first harmonic ---------------------------------------------------------
    const first = await note('raw', hold(0.6));
    const at = first.pressedAt! + 4800;
    const hz = pitch(first.l, at);
    report.raw = { hz, peak: peak(first.l, at, at + 9600) };
    // TRIG 1 plays C: some octave of 261.63 Hz, within 3 cents
    const cents = 1200 * Math.log2(hz / 261.6256);
    expect(Math.abs(cents - 1200 * Math.round(cents / 1200)), `the note is a C (${hz.toFixed(2)} Hz)`).toBeLessThan(3);
    expect(amplitude(first.l, hz, at, at + 9600), 'the fundamental sounds').toBeGreaterThan(0.01);
    // frame 0 is a saw of two harmonics, the second at half the first (the track's own stages colour it a little); no third
    const second = amplitude(first.l, 2 * hz, at, at + 9600) / amplitude(first.l, hz, at, at + 9600);
    expect(second > 0.4 && second < 0.65, `the second harmonic is at ${second.toFixed(3)} of the first`).toBe(true);
    expect(amplitude(first.l, 3 * hz, at, at + 9600) / amplitude(first.l, hz, at, at + 9600), 'no third harmonic').toBeLessThan(0.01);

    // ---- CONVERT FRAMES: the same file with mips, written to the +Drive and loaded in place ---------------------------------------------
    await turn('ENC G', 6); // G the frame count: 64 frames (the knob stops there): the file has 16, FRAMES keeps them all
    await tool(0, 1, 'tbl');
    await view('page2-building');
    const framesToken = await built(0, 16, raw.token);
    await view('page2-frames');
    const converted = await note('frames', hold(0.6));
    const cat = converted.pressedAt! + 4800;
    report.frames = { hz: pitch(converted.l, cat), token: framesToken };
    expect(pitch(converted.l, cat), 'the pitch stays').toBeCloseTo(hz, 0);
    // FRAMES keeps 7 / 8 of the file's level
    expect(amplitude(converted.l, hz, cat, cat + 9600) / amplitude(first.l, hz, at, at + 9600), 'the level is 7 / 8 of the raw table').toBeCloseTo(0.875, 2);

    // ---- CONVERT PITCH and SPECTRAL of a played note, 8 frames --------------------------------------------------------------------------
    expect(await api.select(`/${FOLDER}/pluck`, 1), 'the note takes pool entry 1').toBe(0);
    const note1 = await api.settle(1);
    expect(note1.frames).toBe(72000);
    await turn('ENC G', -6); // 8 frames (the knob stops there)
    await turn('ENC F', 1); // PITCH (the table view of page 2: F the mode)
    await view('page2-pitch-8');
    await tool(1, 1);
    const pitchToken = await built(1, 8, note1.token);
    // reader B alone, first frame: the cycle of 196 Hz, played at the note of TRIG 1
    await set('blend', 127);
    await view('page2-pitch');
    const p = await note('pitch', hold(0.6));
    const pat = p.pressedAt! + 4800;
    report.pitch = { hz: pitch(p.l, pat), h1: amplitude(p.l, hz, pat, pat + 9600), h2: amplitude(p.l, 2 * hz, pat, pat + 9600) };
    expect(pitch(p.l, pat), 'the cycle plays at the note').toBeCloseTo(hz, 0);
    // the first cycle of the note: harmonic h at about 1 / h (the phases keep the sum's peak near the fundamental's)
    expect(amplitude(p.l, 2 * hz, pat, pat + 9600) / amplitude(p.l, hz, pat, pat + 9600), 'the second harmonic of the note').toBeGreaterThan(0.3);
    expect(amplitude(p.l, 1.5 * hz, pat, pat + 9600) / amplitude(p.l, hz, pat, pat + 9600), 'nothing between the harmonics').toBeLessThan(0.02);

    await turn('ENC F', 4); // SPECTRAL (the knob stops there), from the table's level 0 (the eight cycles): a new table in the same entry
    await tool(1, 1);
    const spectralToken = await built(1, 8, pitchToken);
    await view('page2-spectral');
    const s = await note('spectral', hold(0.6));
    report.spectral = { token: spectralToken, peak: peak(s.l, s.pressedAt! + 4800, s.pressedAt! + 14400) };
    expect(peak(s.l, s.pressedAt! + 4800, s.pressedAt! + 14400), 'the spectral table sounds').toBeGreaterThan(0.02);
    await turn('ENC F', -4);

    // ---- GEN: the same seed gives the same table, another seed another one ------------------------------------------------------------------
    await turn('ENC A', 37); // seed 37
    await view('page2-seed');
    /** The first twelve harmonics of a note of reader B, relative to the strongest: what the table sounds like. */
    const sound = async (name: string): Promise<number[]> => {
      const c = await note(name, hold(0.6));
      const from = c.pressedAt! + 4800;
      expect(pitch(c.l, from), `${name} plays at the note`).toBeCloseTo(hz, 0);
      const a = Array.from({ length: 12 }, (_, k) => amplitude(c.l, (k + 1) * hz, from, from + 9600));
      expect(Math.max(...a), `${name} sounds`).toBeGreaterThan(0.02);
      return a.map((v) => v / Math.max(...a));
    };
    const distance = (a: number[], b: number[]): number => Math.max(...a.map((v, i) => Math.abs(v - b[i]!)));
    await tool(1, 0);
    const g1 = await built(1, 8, spectralToken);
    await view('page2-gen');
    const sound37 = await sound('gen-37');
    await turn('ENC A', 1);
    await tool(1, 0);
    const g2 = await built(1, 8, g1);
    const sound38 = await sound('gen-38');
    await turn('ENC A', -1);
    await tool(1, 0);
    await built(1, 8, g2);
    const again37 = await sound('gen-37-again');
    report.gen = { sound37, sound38, again37 };
    expect(distance(sound37, sound38), 'seed 38 is another table').toBeGreaterThan(0.05);
    expect(distance(sound37, again37), 'seed 37 again is the same table').toBeLessThan(0.002);

    // ---- the TBL list: YES on a row sets the pair, NO leaves --------------------------------------------------------------------------------
    await set('blend', 0);
    await src();
    await view('page1-table');
    await ui.tap('PUSH D', 600);
    await ui.tap('DOWN', 150);
    await ui.tap('DOWN', 150);
    await view('tbl-list-2a');
    await ui.tap('YES', 800);
    expect((await held(words))[5]! >> 8, 'YES set TBL to pair 2').toBe(1);
    await ui.tap('PUSH D', 600);
    await ui.tap('UP', 150);
    await ui.tap('NO', 800);
    expect((await held(words))[5]! >> 8, 'NO changed nothing').toBe(1);
    await ui.tap('PUSH D', 600);
    for (let i = 0; i < 16; i++) await ui.tap('UP', 60);
    await ui.tap('YES', 800);
    expect((await held(words))[5]! >> 8, 'back on pair 1').toBe(0);

    // ---- a knob and a p-lock move the words at the DSP ---------------------------------------------------------------
    // table A is the 16-frame saw table: POS A sweeps from 2 harmonics to 62
    const turned = await note('knob', async (clock) => {
      await hold(0.2)(clock);
      await turn('ENC B', 100, 4);
      await hold(0.4)(clock);
    });
    const tk = turned.pressedAt!;
    const end = turned.l.length;
    // the last frame is a saw of 62 harmonics: its edge, held at the end of the sweep, is the largest step a click-free sweep can have
    const edge = largestStep(turned.l, end - 0.3 * RATE, end - 2400);
    report.knob = { step: largestStep(turned.l, tk + 2400, end - 2400), edge, dull: largestStep(first.l, at, at + 9600) };
    expect(amplitude(turned.l, 8 * hz, end - 0.3 * RATE, end - 2400), 'POS A reached the bright frames').toBeGreaterThan(0.002);
    expect(edge, 'the bright frame has the steeper edge').toBeGreaterThan(2 * largestStep(first.l, at, at + 9600));
    expect(largestStep(turned.l, tk + 2400, end - 2400), 'no click while POS A moves').toBeLessThan(1.3 * edge);
    await set('posA', 0);

    // A p-lock: grid recording, trigs on steps 1 and 9, POS A locked on step 9 (the key held, B turned). The pattern plays: the POS A word
    // at the DSP is the track's value on step 1 and the lock on step 9, and the note of step 9 starts on the locked frame without a click.
    await ui.tap('RECORD', 400);
    await ui.tap('TRIG 1', 200);
    await ui.tap('TRIG 9', 200);
    await session.client.inputButton(button('TRIG 9'), true);
    await ui.settle(400, 'the trig is held: a turn locks');
    await turn('ENC B', 30, 4);
    await view('plock-held');
    await session.client.inputButton(button('TRIG 9'), false);
    await ui.settle(300);
    expect((await mem.soundParam(0, 26)) >> 8, 'the track value of POS A stays 0').toBe(0);
    const locked = new Set<number>();
    await session.client.call('pcm.tap', { action: 'start' });
    await session.client.call('pcm.tap', { action: 'capture', path: path.join(shots, 'plock.wav') });
    await ui.tap('PLAY', 100);
    for (let i = 0; i < 120; i++) {
      locked.add((await words())[0]!);
      await ui.settle(25, 'the pattern plays between two reads');
    }
    await ui.tap('STOP', 300);
    await ui.settle(400, 'the last samples reach the capture');
    await session.client.call('pcm.tap', { action: 'capture_stop' });
    await ui.tap('RECORD', 400);
    const pl = readCapture(path.join(shots, 'plock.wav')).l;
    // The first note is step 1 (frame 0: two harmonics), eight steps later (102 BPM: 7058.8 samples a step) the locked one, on a
    // brighter frame. A lock that moves a sounding note (a trigless lock) is the jump of tests/motion.rig.test.ts.
    const on1 = pl.findIndex((v) => Math.abs(v) > 0.002);
    const on9 = on1 + Math.round((8 * 60 * RATE) / 102 / 4);
    const bright = (from: number): number => amplitude(pl, 8 * hz, from + 2400, from + 6400);
    report.plock = { values: [...locked].sort((a, b) => a - b), bright1: bright(on1), bright9: bright(on9) };
    expect(locked.has(0), 'step 1 plays the track value').toBe(true);
    expect(Math.max(...locked), 'step 9 plays the locked POS A').toBeGreaterThan(8 << 8);
    expect(bright(on9), 'the locked step sounds brighter').toBeGreaterThan(10 * bright(on1) + 0.0005);

    // The track's LFOs: the MOD page's DEST list (in the device-test build it lists the machine's words: tests/wave-live.device.test.ts).
    await ui.tap('MOD', 600);
    await turn('ENC D', 3, 4);
    await view('mod-dest-list');
    await ui.tap('NO', 400);
    await ui.tap('SRC', 600);
    page = 1;

    // ---- the DSP's cycles ---------------------------------------------------------------------------------------------------------------
    // A voice of the machine never ends by itself (the track's amp envelope closes it to silence, as for the upstream synth machines), so
    // it costs its block from the track's first note on, held or not. `fresh` was read before the first note; here track 1 runs one
    // reader, then both, then all 16 tracks run both.
    const one = await dspCycles();
    await set('blend', 64);
    const two = await dspCycles();
    for (let t = 1; t < 16; t++) {
      await ui.chord('TRK', `TRIG ${t + 1}`);
      await selectDynamicMachine(runtime, artifacts);
      page = 1;
      await ui.tap(`TRIG ${t + 1}`, 300); // the track's first trig fills its Sound words and starts its voice
      await set('blend', 64, t);
    }
    for (let t = 0; t < 16; t++) await session.client.inputButton(button(`TRIG ${t + 1}`), true);
    await ui.settle(300);
    const sixteen = await dspCycles();
    for (let t = 0; t < 16; t++) await session.client.inputButton(button(`TRIG ${t + 1}`), false);
    await ui.settle(300);
    await ui.chord('TRK', 'TRIG 1');
    report.dsp = { fresh, oneReader: one - fresh, twoReaders: two - fresh, sixteenVoices: sixteen - fresh, perVoice: (sixteen - fresh) / 16 };
    // a stock sample voice costs about 6.9k cycles over an idle one in the same measure (core/voice-pool's device test)
    expect(one - fresh, 'the voice costs its block').toBeGreaterThan(500);
    expect(two - fresh, 'a voice with both readers stays below a stock sample voice').toBeLessThan(6900);
    expect((sixteen - fresh) / 16, 'and so do 16 of them, each').toBeLessThan(6900);
    expect(sixteen, '16 voices leave room in the block (666,667 cycles)').toBeLessThan(0.6 * 666667);
    record(artifacts, 'wave', report);
    writeFileSync(path.join(shots, 'device-report.json'), `${JSON.stringify(report, null, 2)}\n`);
    await session.expectNoFault('wave');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'device' },
);
