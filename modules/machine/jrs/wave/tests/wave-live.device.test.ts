import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, oledPng, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, type Capture, captureNote, selectDynamicMachine, trackApi, until } from './wave-support.ts';
import { amplitude, pitch, sineTable, standardTable, wav } from './wave-signals.ts';

// jrs/wave in the device-test image (patch set `devtest`) on the DT2 1.17 emulator: what the device-test build adds to the upstream machine.
// - The envelope is live: the view's knobs reach the DSP as page words (`_dk_page_word` of core/dsp-link, dk_dsp_link_page_word_set) and the
//   envelope moves POS A, BLND and WARP audibly.
// - The stock LFOs reach the machine's words: LFO 1's DEST takes POS A, POS B, BLND, WARP and DET (the rows' LFO mask, services/rows), and the
//   LFO swings the word the DSP gets.
// What only the firmware shows: the page-word chunk in the frame tail and the DSP's copy, the MOD page's DEST validation, the LFO tick and the
// sound of the DSP. Frames and captures are written to out/runs/wave-live/.
const FOLDER = 'wavelive';
/** The Sound words (mirror indices) of the machine's knobs B, C, E, F, G and the DEST word of LFO 1 (finding 149). */
const WORD = { posA: 26, posB: 27, blend: 31, warp: 32, det: 33 } as const;
const LFO1 = { spd: 102, dest: 105, depth: 109, destWord: 4 } as const;

runtimeTests(
  'WAVE (device test build): the envelope reaches the DSP and moves POS A, BLND and WARP; the LFOs target the machine words',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'wave-live');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/wave', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['_dv_params', '_dk_page_word']);
    await selectDynamicMachine(runtime, artifacts);
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/wave-live');
    mkdirSync(shots, { recursive: true });
    const view = async (name: string) => {
      const fb = await session.client.framebufferGet({ data: true, hash: true });
      writeFileSync(path.join(shots, `${name}.png`), oledPng(Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'))));
      return fb.sha256 ?? '';
    };
    const report: Record<string, unknown> = {};

    // ---- the tables: pair 1 is the 16-frame saw table (A) and a sine (B) -------------------------------------------------------------------
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'std16.wav', wav(standardTable())));
    await backend.put(FOLDER, prepareUpload(sample, 'sine.wav', wav(sineTable(4))));
    expect(await api.select(`/${FOLDER}/std16`, 0), 'the saw table takes entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);
    expect(await api.select(`/${FOLDER}/sine`, 1), 'the sine takes entry 1').toBe(0);
    expect((await api.settle(1)).state).toBe(3);

    // ---- the envelope view sets the page words, which reach the DSP --------------------------------------------------------------------------
    const pageWords = async (track = 0): Promise<number[]> => {
      const b = Buffer.from((await mem.dsp(planSymbol(plan, '_dk_page_word') + 32 * track, 32)).hex, 'hex');
      return Array.from({ length: 8 }, (_, i) => b.readUInt32LE(4 * i));
    };
    const ENV_KNOB = ['ENC A', 'ENC B', 'ENC C', 'ENC E', 'ENC F', 'ENC G'] as const; // ATK DEC SUS REL AMT DEST
    /** Turns the view's control `i` until the DSP's page word `i` of track 1 is `value` knob units (the DSP's copy is the proof). */
    const env = async (i: number, value: number): Promise<void> => {
      for (let n = 0; n < 40; n++) {
        const now = (await pageWords())[i]! >> 8;
        if (now === value) return;
        const d = value - now;
        await session.client.inputTurn(encoder(ENV_KNOB[i]!), i === 5 ? 4 * Math.sign(d) : d);
        await ui.settle(120, 'the page event, the chunk in the frame tail and the DSP copy (a few blocks)');
      }
      if ((await pageWords())[i]! >> 8 !== value) await view(`env-fail-${i}`);
      expect((await pageWords())[i]! >> 8, `envelope word ${i} reaches ${value} at the DSP`).toBe(value);
    };
    await ui.tap('SRC', 600);
    await session.client.inputTurn(encoder('ENC H'), 1); // the envelope view
    await ui.settle(300);
    report.defaults = await pageWords();
    // the defaults of src/wave_env.c went out at the load: DEC 64, REL 32, AMT 64 (0), DEST 0
    expect((report.defaults as number[]).slice(0, 6).map((w) => w >> 8), 'the defaults are at the DSP after the load').toEqual([0, 64, 0, 32, 64, 0]);
    await env(0, 0); // ATK: at once
    await env(2, 127); // SUS: held at the top
    await env(4, 127); // AMT +63
    await view('env-posa');

    const note = (name: string): Promise<Capture> =>
      captureNote(runtime, path.join(shots, `${name}.wav`), async (clock) => until(clock, (await clock()) + 0.6 * RATE));
    /** The fundamental and the harmonics 2, 3 and 8 relative to it, 0.3 s into the note. */
    const spectrum = (c: Capture) => {
      const at = c.pressedAt! + 0.3 * RATE;
      const hz = pitch(c.l, at);
      const a1 = amplitude(c.l, hz, at, at + 9600);
      return { hz, a1, h2: amplitude(c.l, 2 * hz, at, at + 9600) / a1, h3: amplitude(c.l, 3 * hz, at, at + 9600) / a1, h8: amplitude(c.l, 8 * hz, at, at + 9600) / a1 };
    };
    const off = spectrum(await note('env-off')); // DEST OFF: frame 0 of table A, two harmonics
    await env(5, 1); // DEST POS A
    const posA = spectrum(await note('env-posa'));
    await env(5, 3); // DEST BLND: towards table B, the sine
    const blend = spectrum(await note('env-blnd'));
    await env(5, 4); // DEST WARP
    const warp = spectrum(await note('env-warp'));
    report.env = { off, posA, blend, warp, words: await pageWords() };
    const why = JSON.stringify(report.env);
    expect(off.h8, `DEST OFF: no eighth harmonic: ${why}`).toBeLessThan(0.01);
    expect(posA.h8, `DEST POS A: the envelope moves POS A to the bright frames: ${why}`).toBeGreaterThan(0.05);
    expect(blend.h2, `DEST BLND: the envelope blends to the sine (no second harmonic): ${why}`).toBeLessThan(0.3 * off.h2);
    expect(warp.h3, `DEST WARP: the envelope bends the phase (a third harmonic): ${why}`).toBeGreaterThan(0.05);
    for (const s of [off, posA, blend, warp]) expect(Math.abs(1200 * Math.log2(s.hz / off.hz)), `the pitch stays: ${why}`).toBeLessThan(5);
    await env(5, 0);
    await session.client.inputTurn(encoder('ENC H'), -1);
    await ui.settle(300);

    // ---- the LFOs: LFO 1's DEST takes the machine's words; the LFO swings the word at the DSP ---------------------------------------------------
    const soundWord = (index: number) => mem.soundParam(0, index);
    /** CC DEST of LFO 1 = `index` (the firmware's MIDI path stores any index: it is no proof of the list). */
    const dest = async (index: number): Promise<number> => {
      await sendCc(runtime, 1, LFO1.dest, index);
      await ui.settle(150, 'the CC reaches the setter');
      return (await soundWord(LFO1.destWord)) >> 8;
    };
    // The MOD page's DEST list (ModDestListView, which lists only the rows whose LFO mask allows LFO 1): a turn of D opens it, UP to the top
    // (META None), then row i and YES store that row's index in the DEST word. The rows of the SRC group follow Sample Slot, Sample Bank, Tune.
    expect(await dest(25)).toBe(25); // TUNE: a row of the list, so the list opens on it
    await ui.tap('MOD', 600);
    const listed: number[] = [];
    for (let i = 0; i < 12; i++) {
      await session.client.inputTurn(encoder('ENC D'), 4);
      await ui.settle(400, 'the list opens');
      if (i === 0) await view('mod-dest-list');
      for (let u = 0; u < 24; u++) await ui.tap('UP', 40);
      for (let d = 0; d < i; d++) await ui.tap('DOWN', 40);
      await ui.tap('YES', 400);
      listed.push((await soundWord(LFO1.destWord)) >> 8);
    }
    await view('mod-dest-chosen');
    await ui.tap('SRC', 600);
    report.lfoList = listed;
    for (const [name, index] of Object.entries(WORD))
      expect(listed, `the DEST list of LFO 1 has ${name} (index ${index}): ${JSON.stringify(listed)}`).toContain(index);

    // the LFO on POS A, full depth: the POS A word at the DSP (`_dv_params` word 0, rewritten while a voice renders) swings
    expect(await dest(WORD.posA)).toBe(WORD.posA);
    await sendCc(runtime, 1, LFO1.spd, 100);
    await sendCc(runtime, 1, LFO1.depth, 127);
    await ui.settle(300);
    const seen: number[] = [];
    await session.client.inputButton(button('TRIG 1'), true);
    try {
      await ui.settle(200);
      for (let i = 0; i < 60; i++) {
        const b = Buffer.from((await mem.dsp(planSymbol(plan, '_dv_params'), 4)).hex, 'hex');
        seen.push(b.readUInt32LE(0));
        await ui.settle(15, 'the LFO moves between two reads');
      }
    } finally {
      await session.client.inputButton(button('TRIG 1'), false);
    }
    report.lfo = { min: Math.min(...seen), max: Math.max(...seen) };
    expect(Math.max(...seen) - Math.min(...seen), `the LFO swings POS A at the DSP: ${JSON.stringify(report.lfo)}`).toBeGreaterThan(0x1000);
    await sendCc(runtime, 1, LFO1.depth, 64);
    record(artifacts, 'wave-live', report);
    writeFileSync(path.join(shots, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    await session.expectNoFault('wave live');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
