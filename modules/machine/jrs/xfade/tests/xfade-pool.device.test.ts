import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendCc, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-kit.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, amplitude, maxStep, readCapture, selectDynamicMachine, trackApi, wav, sampOff, unitsTo } from './xfade-support.ts';

// jrs/xfade in the device-test image (patch set `devtest`) with core/voice-pool on the DT2 1.17 emulator: an XFADE track takes the 16 voices
// (VOICES 16) and, with PARA, 16 second notes through XFADE's `_xfade_note2` (a second playhead of the voice: the dispatch calls the entry
// the render offers, sdk/dsp/contract/dk_para.inc). The sample is a 440 Hz sine of exactly 440 cycles in FWD.L with XFD 32 (a crossfaded
// loop that joins in phase). What only the firmware shows: the block interrupt's frame, the machines dispatch on the DSP and the sound.
// Notes come in over USB MIDI on channel 1. Captures and the report are written to out/runs/xfade-pool/.
const FOLDER = 'xfadepool';
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler (what core/health reads)
const BUDGET = 1e9 / 1500;
const VEL = 40;
const SYMBOLS = ['vp_voices', 'vp_para', 'vp_log', 'vp_log_n', 'vp_owner', 'vp_gate', 'vp_pair', 'vp_stats', 'vp_snd', 'vp_analog'];

runtimeTests(
  'XFADE on the voice pool: 16 voices, 32 PARA notes at their pitches, Nina stealing, no clicks, the velocity ratio, the DSP cost',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-pool');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, SYMBOLS);
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    await ui.settle(2500);
    const shots = path.join(repoRoot(), 'out/runs/xfade-pool');
    mkdirSync(shots, { recursive: true });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'sine.wav', wav(1, [440, 440])));
    expect(await api.select(`/${FOLDER}/sine`, 0), 'the sine takes entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);

    /** Turns knob `name` until the track's Sound word `index` is within 2 of `value` knob units (PLAY B 26, XFD C 27). */
    const set = async (name: string, index: number, value: number): Promise<void> => {
      let d = 8;
      for (let i = 0; i < 40; i++) {
        d = unitsTo(await mem.soundParam(0, index), value, d, index === 33);
        if (Math.abs(d) <= 2) return;
        await session.client.inputTurn(encoder(name), Math.max(-8, Math.min(8, d)));
        await ui.settle(120, 'the firmware takes the turn');
      }
      expect(Math.abs(((await mem.soundParam(0, index)) >> 8) - value), `${name} reaches ${value}`).toBeLessThanOrEqual(2);
    };
    for (let i = 0; i < 12 && (await mem.soundParam(0, 26)) >> 8 !== 2; i++) {
      await session.client.inputTurn(encoder('ENC B'), ((await mem.soundParam(0, 26)) >> 8) > 2 ? -4 : 4);
      await ui.settle(200, 'the firmware takes the turn');
    }
    expect((await mem.soundParam(0, 26)) >> 8, 'PLAY is FWD.L').toBe(2);
    await set('ENC C', 27, 32);

    const sym = (n: string) => planSymbol(plan, n);
    const poke = (name: string, i: number, v: number) =>
      session.client.call('mem.cf.write', { addr: sym(name) + i, hex: v.toString(16).padStart(2, '0') });
    /** VOICES 16 on track 1 (core/voice-pool reserves; the other tracks DYN to leave room) or 1 everywhere: all 16 bytes in one write. */
    const voicesAll = (v: number[]) => session.client.call('mem.cf.write', { addr: sym('vp_voices'), hex: Buffer.from(v).toString('hex') });
    const voices16 = () => voicesAll([16, ...Array(15).fill(0xff)]);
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
    const dspCycles = async (n = 40): Promise<number> => {
      let sum = 0;
      for (let i = 0; i < n; i++) {
        sum += await mem.cf(REC);
        await ui.settle(5, 'the next DSP blocks');
      }
      return sum / n;
    };
    const notes = async (list: number[], on: boolean, vel = VEL) => {
      for (const n of list) {
        if (on) await sendNote(runtime, 1, n, vel);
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
    const hz = (n: number) => 440 * 2 ** ((n - 60) / 12);
    /** Each note's component against the quarter tones beside it, over the last second of `x`. */
    const tones = (x: Float32Array, list: number[]) =>
      list.map((n) => {
        const [from, to] = [x.length - RATE, x.length];
        const on = amplitude(x, hz(n), from, to);
        const side = Math.max(amplitude(x, hz(n) * 2 ** (1 / 24), from, to), amplitude(x, hz(n) * 2 ** (-1 / 24), from, to));
        return { n, on, side };
      });
    const report: Record<string, unknown> = {};
    const fresh = await dspCycles();

    // ---- the reference: one note 60 on VOICES 1, at velocity 127 and VEL -----------------------------------------------------------------
    const level = async (vel: number) => {
      const x = await capture(`one-${vel}`, async () => {
        await notes([60], true, vel);
        await ui.settle(600, 'the note sounds');
        await notes([60], false);
      });
      await ui.settle(800, 'the release');
      return amplitude(x, 440, x.length - 0.4 * RATE, x.length);
    };
    const one127 = await level(127);
    const oneVel = await level(VEL);
    report.one = { v127: one127, [`v${VEL}`]: oneVel };
    expect(one127, 'one note sounds').toBeGreaterThan(0.01);

    // ---- VOICES 16: 16 notes on the 16 slots, each at its pitch --------------------------------------------------------------------------
    // The pool writes only the frame of a block: every stock Sound word of the XFADE track (its knob words, H the stock LEV (34), AMP, FLTR) must be the
    // same after all the steals, fades, PARA and ANALOG below.
    const soundWords = async () => Promise.all([...Array(72).keys()].map((i) => mem.soundParam(0, i)));
    const soundBefore = await soundWords();
    const soundDiff = (a: number[], b: number[]) => a.flatMap((v, i) => (v === b[i] ? [] : [`${i}: ${v} -> ${b[i]}`]));
    expect(soundBefore[34], 'H (the stock LEV) is not 0').toBeGreaterThan(0);
    await voices16();
    const sixteen = [...Array(16).keys()].map((i) => 48 + 2 * i);
    const s16 = await stats();
    const x16 = await capture('sixteen', async () => {
      await notes(sixteen, true);
      await ui.settle(1300, 'the 16 notes sound');
    });
    const cycles16 = await dspCycles();
    const t16 = tones(x16, sixteen);
    report.sixteen = { gate: await bytes('vp_gate', 16), tones: t16, cycles: cycles16 - fresh, total: cycles16 };
    const why16 = JSON.stringify(report.sixteen);
    expect(await bytes('vp_gate', 16), `all 16 slots held: ${why16}`).toEqual(Array(16).fill(1));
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
    // the second notes leave without a click
    const xl = await capture('para-leave', async () => {
      await ui.settle(100, 'steady');
      await notes(thirtyTwo.slice(16), false);
      await ui.settle(400, 'the second notes released');
    });
    report.leave = { steady: maxStep(xl, 0, Math.round(0.08 * RATE)), leave: maxStep(xl, Math.round(0.08 * RATE), xl.length) };
    await notes([...thirtyTwo, 80], false);
    await ui.settle(1500, 'everything releases');
    expect(await bytes('vp_gate', 16), 'nothing held after PARA').toEqual(Array(16).fill(0));
    let pairs = await bytes('vp_pair', 16);
    for (let i = 0; i < 40 && pairs.some((p) => p); i++) {
      await ui.settle(250, 'the release tails end');
      pairs = await bytes('vp_pair', 16);
    }
    expect(pairs, 'no second note left after the release tails').toEqual(Array(16).fill(0));

    // ---- the velocity ratio: VOICES 1, PARA TIME, note 60 at 127, then note 67 at VEL pairs onto its voice ---------------------------------
    await voicesAll(Array(16).fill(1));
    const xv = await capture('velocity', async () => {
      await notes([60], true, 127);
      await ui.settle(300, 'the first note');
      await notes([67], true, VEL);
      await ui.settle(800, 'the pair sounds');
    });
    const [a60, a67] = [amplitude(xv, hz(60), xv.length - 0.5 * RATE, xv.length), amplitude(xv, hz(67), xv.length - 0.5 * RATE, xv.length)];
    // the voice's level follows the first note's velocity on the stock curve, the second note's on the same curve: the ratio of two single notes
    report.velocity = { a60, a67, ratio: a67 / a60, want: oneVel / one127 };
    const whyV = JSON.stringify(report.velocity);
    expect(Math.abs(Math.log(a67 / a60 / (oneVel / one127))), `the second note's level against the first is that of two single notes: ${whyV}`).toBeLessThan(0.15);
    await notes([60, 67], false);
    await poke('vp_para', 0, 0);
    await ui.settle(1500, 'the release');
    expect(report.leave && (report.leave as { leave: number }).leave, `no click when the second notes leave: ${JSON.stringify(report.leave)}`).toBeLessThan(
      1.3 * (report.leave as { steady: number }).steady + 0.002,
    );

    // ---- KEYBOARD, with the settings of the hardware report (VOICES 16, PARA TIME, ANALOG 127, ADSR): chords let go in every order and
    // the 13 keys let go in reverse: the stock keyboard's note-on for the key held before the one let go keeps that key's voice (no second
    // voice that its one note-off would leave held); 13 keys take 13 voices without pairing; after the tails nothing is held or sounds.
    expect(soundDiff(soundBefore, await soundWords()), 'steals, fades and PARA: no Sound word of the XFADE track changes').toEqual([]);
    await voices16();
    await poke('vp_para', 0, 1);
    await poke('vp_analog', 0, 127);
    await sendCc(runtime, 1, 83, 16);
    await sendCc(runtime, 1, 87, 127);
    await ui.settle(200, 'ADSR, REL 16');
    const soundKeys = await soundWords(); // REL (54) and the ADSR mode (60) are the CCs' own
    const press = async (k: string, down: boolean, ms = 20) => {
      await session.client.inputButton(button(k), down);
      await ui.settle(ms, 'a key');
    };
    const keyNotes: Record<number, number> = { 2: 61, 3: 63, 5: 66, 6: 68, 7: 70, 9: 60, 10: 62, 11: 64, 12: 65, 13: 67, 14: 69, 15: 71, 16: 72 };
    const keys = Object.keys(keyNotes).map(Number);
    await press('KEYBOARD', true, 10);
    await press('KEYBOARD', false, 200);
    const k0 = await stats();
    for (const order of [[9, 11, 13], [13, 11, 9], [11, 13, 9]]) {
      for (const k of [9, 11, 13]) await press(`TRIG ${k}`, true);
      for (const k of order) await press(`TRIG ${k}`, false, 40);
    }
    for (const k of keys) await press(`TRIG ${k}`, true, 5);
    await ui.settle(200, 'the 13 keys sound');
    const kGate = await bytes('vp_gate', 16);
    const kPair = await bytes('vp_pair', 16);
    for (const k of [...keys].reverse()) await press(`TRIG ${k}`, false, 5);
    const k1 = await stats();
    await ui.settle(800, 'the release tails');
    const xk = await capture('keys-after', async () => {
      await ui.settle(200, 'what still sounds');
    });
    const kTones = keys.map((k) => amplitude(xk, hz(keyNotes[k]!), 0, xk.length));
    report.keys = { kGate, kPair, gate: await bytes('vp_gate', 16), pair: await bytes('vp_pair', 16), snd: (await mem.cf(sym('vp_snd'))) >>> 0, kTones, starts: k1[0]! - k0[0]!, steals: k1[1]! - k0[1]! };
    const whyK = JSON.stringify(report.keys);
    expect(kGate.filter((g) => g).length, `13 keys hold 13 voices: ${whyK}`).toBe(13);
    expect(kPair, `no key pairs while voices are free: ${whyK}`).toEqual(Array(16).fill(0));
    expect(k1[0]! - k0[0]!, `9 chord notes and 13 keys start 22 notes, the key stack's note-ons none: ${whyK}`).toBe(22);
    expect(k1[1]! - k0[1]!, `no steal: ${whyK}`).toBe(0);
    expect(await bytes('vp_gate', 16), `nothing held after the keys: ${whyK}`).toEqual(Array(16).fill(0));
    expect((await mem.cf(sym('vp_snd'))) & 0xffff, `no amp envelope sounds after the tails: ${whyK}`).toBe(0);
    for (const [i, a] of kTones.entries()) expect(a, `key ${keys[i]} is silent after its tail: ${whyK}`).toBeLessThan(0.001);
    await press('KEYBOARD', true, 10);
    await press('KEYBOARD', false, 100);
    await poke('vp_analog', 0, 0);
    await poke('vp_para', 0, 0);
    await voicesAll(Array(16).fill(1));
    expect(soundDiff(soundKeys, await soundWords()), 'KEYBOARD with VOICES 16, PARA, ANALOG: no Sound word of the XFADE track changes').toEqual([]);

    // ---- The hardware report "LEV at 0 after changing voices": SETTINGS > DIGIKIT > VOICES, PARA and ANALOG of track 1 changed in the
    // menu itself, with notes held and without, a turn of every encoder while the menu is open, then the project saved and loaded
    // again: no Sound word of the XFADE track changes (H, the stock LEV, is word 34).
    const menuBefore = await soundWords();
    const taps = async (k: string, n = 1, ms = 60) => {
      for (let i = 0; i < n; i++) await ui.tap(k, ms);
    };
    const first = async (name: string) => (await bytes(name, 1))[0]!;
    const menu: Record<string, unknown> = {};
    await notes([60, 64], true);
    await taps('NO', 4, 150);
    await taps('SETTINGS', 1, 700);
    await taps('DOWN', 24, 40); // DIGIKIT is the last row of SETTINGS
    await taps('YES', 1, 700);
    await taps('UP', 10, 40);
    await taps('DOWN', 6); // VOICES (after DIRECT JUMP and TUNE SNAP)
    await taps('YES', 1, 600);
    await taps('UP', 18, 40); // TRACK 1
    await taps('YES', 1, 600); // its value list, on the current value (1; the other tracks reserve the rest: DYN or 1)
    await taps('UP');
    await taps('YES', 1, 400); // DYN
    menu.voices = await first('vp_voices');
    await notes([67, 71, 72], true);
    for (const e of ['ENC A', 'ENC B', 'ENC C', 'ENC D', 'ENC E', 'ENC F', 'ENC G', 'ENC H', 'LEVEL']) {
      await session.client.inputTurn(encoder(e), -8);
      await ui.settle(120, 'the firmware takes the turn');
    }
    menu.turned = soundDiff(menuBefore, await soundWords());
    await notes([60, 64, 67, 71, 72], false);
    await taps('DOWN');
    await taps('YES', 1, 400); // 1 again
    menu.voicesBack = await first('vp_voices');
    await taps('NO', 1, 300); // the VOICES page
    await taps('NO', 1, 300);
    await taps('DOWN'); // PARA
    await taps('YES', 1, 600);
    await taps('UP', 18, 40);
    await taps('YES', 1, 500); // the mode choice
    await taps('UP', 6, 40);
    await taps('DOWN');
    await taps('YES', 1, 400);
    menu.para = await first('vp_para');
    await notes([60, 64], true);
    await taps('YES', 1, 500);
    await taps('UP', 6, 40);
    await taps('YES', 1, 400);
    menu.paraBack = await first('vp_para');
    await notes([60, 64], false);
    await taps('NO', 1, 300);
    await taps('DOWN'); // ANALOG
    await taps('YES', 1, 600);
    await taps('UP', 18, 40);
    await taps('DOWN'); // TRACK 1 (the first row is ALL)
    await taps('RIGHT', 5, 30);
    menu.analog = await first('vp_analog');
    await taps('LEFT', 5, 30);
    menu.analogBack = await first('vp_analog');
    await taps('NO', 5, 150);
    menu.afterMenu = soundDiff(menuBefore, await soundWords());
    await savePanelProject(runtime);
    await loadPanelProject(runtime);
    menu.afterReload = soundDiff(menuBefore, await soundWords());
    report.menu = menu;
    console.info(`xfade-pool menu: ${JSON.stringify(menu)}`);
    expect([menu.voices, menu.voicesBack, menu.para, menu.paraBack, menu.analog, menu.analogBack], `the menu changed the settings: ${JSON.stringify(menu)}`).toEqual([0xff, 1, 1, 0, 5, 0]);
    expect(menu.turned, 'an encoder turned inside the DIGIKIT menu changes no Sound word').toEqual([]);
    expect(menu.afterMenu, 'VOICES, PARA and ANALOG changed in the menu: no Sound word of the XFADE track changes').toEqual([]);
    expect(menu.afterReload, 'the project saved and loaded: the Sound words are the same').toEqual([]);

    report.dsp = { fresh, sixteenVoices: cycles16, thirtyTwoNotes: cycles32, budget: BUDGET };
    record(artifacts, 'xfade-pool', report);
    writeFileSync(path.join(shots, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    console.info(`xfade-pool: DSP cycles idle ${fresh.toFixed(0)}, 16 voices ${cycles16.toFixed(0)}, 32 notes ${cycles32.toFixed(0)} of ${BUDGET.toFixed(0)}`);
    await session.expectNoFault('xfade pool');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
