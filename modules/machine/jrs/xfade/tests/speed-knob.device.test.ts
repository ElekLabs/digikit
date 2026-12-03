import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, oledPng, repoRoot, type Device } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { RATE, selectDynamicMachine, trackApi, wav, sampOff } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: SPEED's knob indicator on SRC page 1 (src/knob_glyph.c, xfade_speed_knob in src/speed.c). The module draws
// G's encoder over the stock one: the free range over the whole travel, a bar length at the place of its speed for the tempo, STRT and LEN (the
// glyph of the free value just below it), one outside the free range at the nearest end; FUNC + G stops on 0 among the bar lengths in speed order
// (the order itself is host-tested in test_speed_sweep.py). What only the firmware shows: the page's drawn indicator after a FUNC jump, a plain
// sweep, a tempo change while the page is shown, a held trig's lock and TRK + G; TRK + FUNC + G's stop on 0. Frames go to out/runs/xfade-ui/indicator/.
const FOLDER = 'xfadekn';
const SYNC = 122; // XFADE_SPEED_SYNC: codes 0 .. 5 are 8, 4, 2, 1, 1/2, 1/4 bars
const bar = (code: number) => (SYNC + code) << 8;
const FREE_TOP = ((SYNC - 1) << 8) | 0x7f;
const ZERO = 64 << 8;
const SPEED_WORD = 33; // knob G's sound word
const MAX_EVENTS = 24; // the stock filter swallows the first counts of an idle control (finding 03)

runtimeTests(
  'XFADE SPEED indicator: a bar length drawn at its speed\'s place (FUNC, sweep, tempo, trig held, TRK); FUNC stops on 0',
  async (runtime) => {
    const { session, dk } = runtime;
    const c = session.client;
    const d = session.options.device as Device;
    const artifacts = liveArtifacts(session, 'xfade-speed-knob');
    const ui = panelKeys(runtime);
    const api = trackApi(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime);
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'a.wav', wav(2, [440, 440], (n) => (n < RATE / 4 ? 1 : 0))));
    expect(await api.select(`/${FOLDER}/a`, 0), 'the sample takes pool entry 0').toBe(0);
    expect((await api.settle(0)).state, 'the entry is ready').toBe(3);

    const out = path.join(repoRoot(), 'out/runs/xfade-ui/indicator', process.env.XFADE_KNOB_SHOTS ?? 'after');
    mkdirSync(out, { recursive: true });
    /** G's 17 x 17 encoder tile on the OLED (x 77 .. 93, y 40 .. 56) as rows of '#' and '.'; the frame goes to `name`.png. */
    const shot = async (name: string) => {
      const fb = Uint8Array.from(Buffer.from((await c.framebufferGet({ data: true })).data_b64 ?? '', 'base64'));
      writeFileSync(path.join(out, `${name}.png`), oledPng(fb));
      const rows: string[] = [];
      for (let y = 40; y <= 56; y++) {
        let r = '';
        for (let x = 77; x <= 93; x++) r += (fb[7 - (y >> 3) + 8 * x]! >> (y & 7)) & 1 ? '#' : '.';
        rows.push(r);
      }
      return rows.join('/');
    };
    const speed = async () => (await mem.soundParam(0, SPEED_WORD)) & 0xffff;
    /** One G event at a time in `dir` until the base value changes (`events`: that many events, for a lock or TRK edit). */
    const turn = async (dir: number, o: { events?: number } = {}) => {
      const was = await speed();
      for (let i = 0; i < (o.events ?? MAX_EVENTS); i++) {
        await bounded(() => c.inputTurn(encoder('ENC G'), dir));
        await ui.settle(150, 'the gap between encoder events');
        if (!o.events && (await speed()) !== was) break;
      }
      await ui.settle(150);
      return speed();
    };
    /** FUNC held: the first event arms the page turn's FUNC lead-in (in `dir`); right after an earlier FUNC turn it may step already. */
    const func = async (down: boolean, dir = 1) => {
      await c.inputButton(button('FUNC'), down);
      await ui.settle(100);
      if (down) {
        await bounded(() => c.inputTurn(encoder('ENC G'), dir));
        await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
      }
    };
    /** FUNC + G one stop at a time in each of `dirs`; the value each step stored (a lead-in that stepped counts as the first). */
    const funcSteps = async (dirs: number[]) => {
      const was = await speed();
      await func(true, dirs[0]!);
      const values: number[] = [];
      const led = await speed();
      if (led !== was) values.push(led);
      for (const dir of dirs.slice(values.length)) values.push(await turn(4 * dir));
      await func(false);
      return values;
    };
    const anchor = (name: string) => portAnchorAddress(d, FIRMWARE[d], name);
    const tempoAt = (await c.memPeek(anchor('cf.seq.data.tempo_operand')))! >>> 0;
    const setTempo = async (bpm: number) => {
      await c.call('mem.cf.write', { addr: tempoAt, hex: (bpm * 120).toString(16).padStart(8, '0') });
      await ui.settle(400, 'the module reads the tempo; the page redraws');
    };
    const turnTo = async (enc: string, word: number, target: number) => {
      for (let i = 0; i < 2000; i++) {
        const v = (await mem.soundParam(0, word)) & 0xffff;
        if (v >> 8 === target >> 8) return v;
        await bounded(() => c.inputTurn(encoder(enc), v < target ? 1 : -1));
        await ui.settle(150);
      }
      return (await mem.soundParam(0, word)) & 0xffff;
    };

    // page 1 (the machine's selection shows it), 120 BPM, LEN 64 of the 2 s sample: 1 bar plays word 8284 (-31.6), 1/2 bar 16476 (+0.4)
    await setTempo(120);
    const len = await turnTo('ENC F', 32, 64 << 8);
    await ui.settle(1000, 'the encoder\'s acceleration runs out');
    await shot('zero');

    // 1. FUNC from 0: down 1 bar, up 0 (no bar length between), up 1/2 bar, down 0
    const funcZero = await funcSteps([-1, 1, 1, -1]);
    // 2. FUNC to 1 bar: drawn as the free value just below its place; a plain step down is that value, a plain step up lands on the stop again
    const funcBar = await funcSteps([-1]);
    const barFunc = await shot('1bar-func');
    const w = await turn(-1);
    const free = await shot('1bar-free-below');
    const back = await turn(1);
    const barPlain = await shot('1bar-plain');
    // 3. 90 BPM while the page is shown: the stop's place moves (slower), the stored 1BAR does not
    await setTempo(90);
    const stored90 = await speed();
    const bar90 = await shot('1bar-90bpm');
    const w90 = await turn(-1);
    const free90 = await shot('1bar-90bpm-free-below');
    await turn(1);
    await setTempo(120);
    const bar120 = await shot('1bar-120bpm-again');
    // 4. out of range: at 220 BPM 1/4 bar (31831) lies above +57: drawn at the top end, as +57
    await setTempo(220);
    const funcOut = await funcSteps([1, 1, 1]); // 0, 1/2 bar, 1/4 bar
    const quarterOut = await shot('quarter-220bpm');
    const leave = await turn(1);
    let top = leave;
    for (let i = 0; i < 8 && top !== FREE_TOP; i++) top = await turn(16, { events: 1 });
    const topShot = await shot('top');
    await setTempo(120);
    // 5. a held trig's lock: base +57; TRIG 1 held, FUNC + G locks 1/4 bar (24668 at 120 BPM), drawn as the free value below it
    await ui.tap('RECORD', 200);
    await ui.tap('TRIG 1', 200);
    await ui.settle(1000, 'the encoder\'s acceleration runs out');
    const base = await shot('base-top');
    await c.inputButton(button('TRIG 1'), true);
    await ui.settle(200);
    await func(true, -1);
    for (let i = 0; i < MAX_EVENTS && (await shot('trig-held-quarter')) === base; i++) {
      await bounded(() => c.inputTurn(encoder('ENC G'), -4)); // one stop: the first event that draws a change
      await ui.settle(150);
    }
    await func(false);
    const locked = await shot('trig-held-quarter');
    await c.inputButton(button('TRIG 1'), false);
    await ui.settle(300);
    const released = await shot('trig-released');
    // the base to 1/4 bar and one step below it: the glyph of the lock
    const baseQuarter = await funcSteps([-1]);
    const wq = await turn(-1);
    const freeQ = await shot('quarter-free-below');
    // 6. TRK + G (Control All): one step up lands on 1/4 bar, drawn at its place
    await c.inputButton(button('TRK'), true);
    await ui.settle(200);
    await turn(1);
    const trkHeld = await shot('trk-quarter');
    await c.inputButton(button('TRK'), false);
    await ui.settle(300);
    const trk = await speed();
    const trkShot = await shot('trk-released');
    // TRK + FUNC + G (the class step on every track's value): down from 1/4 bar: 1/2 bar, then 0
    await c.inputButton(button('TRK'), true);
    await ui.settle(200);
    const trkFunc = await funcSteps([-1, -1]);
    await c.inputButton(button('TRK'), false);
    await ui.settle(300);
    await ui.tap('RECORD', 200);

    const report = { len, funcZero, funcBar, w, back, stored90, w90, funcOut, leave, top, baseQuarter, wq, trk, trkFunc };
    record(artifacts, 'speed-knob', report);
    const why = JSON.stringify(report);
    console.log(`XKN ${why}`);
    expect(len, `LEN 64: ${why}`).toBe(64 << 8);
    expect(funcZero, `FUNC from 0: 1BAR, 0, 1/2B, 0: ${why}`).toEqual([bar(3), ZERO, bar(4), ZERO]);
    expect(funcBar, `FUNC down from 0: 1BAR: ${why}`).toEqual([bar(3)]);
    expect(w < SYNC << 8 && back === bar(3), `a plain step down leaves 1BAR, one up lands on it: ${why}`).toBe(true);
    expect(barFunc, '1BAR (FUNC) is drawn as the free value below its place').toBe(free);
    expect(barPlain, '1BAR (plain sweep) is drawn as the free value below its place').toBe(free);
    expect(barFunc, '1BAR is not drawn at the top end').not.toBe(topShot);
    expect(stored90, `a tempo change keeps 1BAR: ${why}`).toBe(bar(3));
    expect(bar90, 'at 90 BPM 1BAR is drawn at its new place (live)').not.toBe(barFunc);
    expect(bar90, 'at 90 BPM 1BAR is drawn as the free value below its new place').toBe(free90);
    expect(bar120, 'back at 120 BPM 1BAR is drawn at its old place').toBe(barFunc);
    expect(funcOut, `FUNC up at 220 BPM: 0, 1/2B, 1/4B: ${why}`).toEqual([ZERO, bar(4), bar(5)]);
    expect(top, `plain turns up end at +57: ${why}`).toBe(FREE_TOP);
    expect(quarterOut, '1/4B above the free range is drawn at the top end').toBe(topShot);
    expect(base, 'the base +57 is drawn at the top end').toBe(topShot);
    expect(baseQuarter, `FUNC down from +57: 1/4B: ${why}`).toEqual([bar(5)]);
    expect(locked, 'a held trig\'s 1/4B lock is drawn as the free value below its place').toBe(freeQ);
    expect(locked, 'the held trig\'s lock is drawn, not the base').not.toBe(base);
    expect(released, 'the base again after the release').toBe(base);
    expect(trk, `TRK + G one step up lands on 1/4B: ${why}`).toBe(bar(5));
    expect([trkHeld, trkShot], 'TRK + G: 1/4B drawn at its place').toEqual([freeQ, freeQ]);
    expect(trkFunc, `TRK + FUNC + G down from 1/4B: 1/2B, 0: ${why}`).toEqual([bar(4), ZERO]);
    await session.expectNoFault('speed-knob');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
