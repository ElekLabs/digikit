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
import { RATE, captureNote, selectDynamicMachine, trackApi, until, wav, sampOff } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: SPEED (knob G) is a fine parameter whose FUNC step snaps to bar lengths of the loop region at the tempo
// (src/speed.c, dk_param_fine and dk_param_step of the machines service), a plain turn stays in the free range (dk_param_plain through
// core/plock-class-step's plain-turn hooks: it stops at +57 and leaves a bar length at the speed that bar length plays), and SRC page 2 shows a held
// trig's p-locks while it is held (cf.page.fn.display_value). What only the firmware shows: the page turn's fine encoder curve on a module parameter,
// its plain and FUNC turns and p-lock edits reaching the service's class object, the clock's tempo word on the DSP (the loop's period in bars), and the
// page's held-step value.
// Page frames are written to out/runs/devtest/.
const FOLDER = 'xfadesp';
const SECONDS = 2; // one bar at 120 BPM
/** Bound of encoder events per gesture: the stock filter swallows the first counts of an idle control (finding 03). */
const MAX_EVENTS = 24;
const SYNC = 122; // XFADE_SPEED_SYNC: codes 0 .. 5 are 8, 4, 2, 1, 1/2, 1/4 bars
const bar = (code: number) => (SYNC + code) << 8;
const FREE_TOP = ((SYNC - 1) << 8) | 0x7f; // the top of a plain turn (shown +57)
/** The free SPEED word of the speed at which the region (LEN `len` raw of the 2 s sample, START 0) lasts `bars` bars at 120 BPM (src/dsp/speed.inc). */
const freeWord = (len: number, bars: number) => 0x4000 + 8192 * Math.log2(((len / 0x7f00) * SECONDS * 48000 * 14400) / (48000 * 28800 * bars));

type Write = { code: number; value: number };

runtimeTests(
  'XFADE SPEED: fine turns, FUNC snaps to bar lengths that follow the tempo and the region, p-locks; page 2 shows a held trig\'s locks',
  async (runtime) => {
    const { session, dk } = runtime;
    const c = session.client;
    const d = session.options.device as Device;
    const anchor = (name: string) => portAnchorAddress(d, FIRMWARE[d], name);
    const artifacts = liveArtifacts(session, 'xfade-speed');
    const ui = panelKeys(runtime);
    const api = trackApi(runtime);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF

    // a tone burst of 0.25 s at the start of a 2 s sample: the loop's period is the time between two bursts
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'a.wav', wav(SECONDS, [440, 440], (n) => (n < RATE / 4 ? 1 : 0))));
    expect(await api.select(`/${FOLDER}/a`, 0), 'the sample takes pool entry 0').toBe(0);
    expect((await api.settle(0)).state, 'the entry is ready').toBe(3);

    const shots = path.join(repoRoot(), 'out/runs/devtest');
    mkdirSync(shots, { recursive: true });
    const shot = async (name: string) => {
      const fb = await c.framebufferGet({ data: true });
      const bytes = Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'));
      writeFileSync(path.join(shots, `xfade-speed-${name}.png`), oledPng(bytes));
      return Buffer.from(bytes).toString('hex');
    };

    /** The writes at `pc` (stack: obj, code, value at `at`) of `events` encoder events of `detents` on `enc`, `gapMs` emulated ms apart (with `until`:
     * events until one wrote). */
    const turn = async (enc: string, detents: number, o: { events?: number; gapMs?: number; untilWrite?: boolean; lock?: boolean } = {}) => {
      const pc = o.lock ? anchor('cf.param.site.lock_delta.step_call') + 0xc : anchor('cf.param.fn.set_value');
      const at = o.lock ? 1 : 2;
      await c.pcProbeClear();
      await c.pcProbeSet({ keep: 64, probes: [{ pc, label: 'w', stack: at + 2 }] });
      const hits = async () => (await c.pcProbeReport()).probes[0]!.hits;
      const n = o.untilWrite ? MAX_EVENTS : (o.events ?? 1);
      for (let i = 0; i < n; i++) {
        await bounded(() => c.inputTurn(encoder(enc), detents));
        await ui.settle(o.gapMs ?? 150, 'the gap between encoder events (the stock encoder scales by event rate)');
        if (o.untilWrite && (await hits()).length > 0) break;
      }
      await ui.settle(150);
      const w: Write[] = (await hits()).map((h) => ({ code: Number(h.stack[at]) >>> 0, value: Number(h.stack[at + 1]) & 0xffff }));
      await c.pcProbeClear();
      return w;
    };
    const func = async (down: boolean) => {
      await c.inputButton(button('FUNC'), down);
      await ui.settle(100);
      if (down) {
        // the first event with FUNC held arms the page turn's FUNC lead-in; it writes nothing
        await bounded(() => c.inputTurn(encoder('ENC G'), 1));
        await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
      }
    };
    /** FUNC + G one event at a time in `dir`; the value each event stored. */
    const funcSteps = async (dir: 1 | -1, n: number, lock = false) => {
      const values: number[] = [];
      for (let i = 0; i < n; i++) values.push((await turn('ENC G', 4 * dir, { untilWrite: true, lock })).at(-1)?.value ?? -1);
      return values;
    };
    /** `enc` (the knob of sound word `word`, track 1) one event at a time toward the raw value `target` (whole units): the base value from memory. */
    const mem = memory(session);
    const turnTo = async (enc: string, word: number, target: number) => {
      let v = (await mem.soundParam(0, word)) & 0xffff;
      for (let i = 0; i < 200 && v >> 8 !== target >> 8; i++) {
        await turn(enc, v < target ? 1 : -1, { untilWrite: true });
        v = (await mem.soundParam(0, word)) & 0xffff;
      }
      return v;
    };

    // the clock's tempo word (BPM x 120, through the operand of its writer): written as the clock's source writes it, so the sequencer, the LFOs and
    // dk_machine_tempo run at it (shortcut: the stock TEMPO page's own value is not changed)
    const tempoAt = (await c.memPeek(anchor('cf.seq.data.tempo_operand')))! >>> 0;
    const tempo = async () => (await c.memPeek(tempoAt))! >>> 0;
    const setTempo = async (bpm: number) => {
      await c.call('mem.cf.write', { addr: tempoAt, hex: (bpm * 120).toString(16).padStart(8, '0') });
      await ui.settle(300, 'the module sends the tempo page word (20 ms tick) and the DSP takes it');
      return (await tempo()) / 120;
    };

    /** The loop's period in seconds: the mean time between tone-burst onsets (RMS of 10 ms windows) over `seconds` of a held note in FWD.L; then FWD,
     * so the voice ends at the region's end (a loop sounds on after the key's release). */
    const period = async (name: string, seconds: number) => {
      await turnTo('ENC B', 26, 2 << 8);
      const cap = await captureNote(runtime, path.join(shots, `xfade-speed-${name}.wav`), async (clock) => until(clock, (await clock()) + RATE * seconds));
      const win = RATE / 100;
      const rms: number[] = [];
      for (let i = cap.pressedAt!; i + win < cap.l.length; i += win) {
        let e = 0;
        for (let j = i; j < i + win; j++) e += cap.l[j]! * cap.l[j]!;
        rms.push(Math.sqrt(e / win));
      }
      const top = Math.max(...rms);
      const onsets: number[] = [];
      let quiet = 10; // the press starts the first burst
      let armed = false; // 100 ms of quiet arm an onset; a window the burst only starts in (under 0.3 of the top) keeps it armed
      rms.forEach((r, k) => {
        armed ||= quiet >= 10;
        if (r > 0.3 * top && armed) {
          onsets.push(cap.pressedAt! + k * win);
          armed = false;
        }
        quiet = r < 0.05 * top ? quiet + 1 : 0;
      });
      await turnTo('ENC B', 26, 3 << 8);
      const gaps = onsets.slice(1).map((o, i) => (o - onsets[i]!) / RATE);
      console.log(`XSP period ${name} top ${top.toFixed(3)} onsets ${onsets.length}`);
      return { gaps, mean: gaps.length ? gaps.reduce((a, b) => a + b, 0) / gaps.length : 0 };
    };

    await ui.tap('SRC', 300); // SRC page 2 (the machine's selection leaves page 1)
    // 1. a plain turn of G: fine steps when slow, a larger step for a fast turn (the TUNE row's encoder curve)
    const first = (await turn('ENC G', 1, { untilWrite: true })).at(-1)!;
    const slow = await turn('ENC G', 1, { events: 6, gapMs: 100 });
    const fast = await turn('ENC G', 16, { events: 3, gapMs: 30 });
    console.log(`XSP turns ${JSON.stringify({ first, slow, fast })}`);
    const speedCode = first.code;
    const slowSteps = [first, ...slow].map((w) => w.value).map((v, i, a) => (i ? v - a[i - 1]! : 0)).slice(1);
    const fastStep = (fast.at(-1)?.value ?? 0) - (fast[0]?.value ?? 0);
    const page1Plain = await shot('page2-plain');

    // 2. PLAY FWD.L (B) for the captures, which loop the region (period sets it)
    const play = await turnTo('ENC B', 26, 2 << 8);

    // 3. FUNC + G at 120 BPM over the whole sample (2 s): 1/2 bar is the next speed up from ~1x, then down to the slowest bar length in range
    const bpm120 = await setTempo(120);
    await ui.settle(1000, 'the encoder\'s acceleration of the fast turn runs out');
    await func(true);
    const up = await funcSteps(1, 1);
    const down = await funcSteps(-1, 4); // 1 bar, 2, 4, then 8 needs 0.125x: held at 4
    const back = await funcSteps(1, 2); // 2 bars, 1 bar
    await func(false);
    await ui.tap('SRC', 300); // page 1
    await ui.tap('SRC', 300); // page 2
    const page1Bar = await shot('page2-1bar');
    const p120 = await period('bar1-120', 7);

    // 4. the bar length follows the tempo and the region
    const bpm90 = await setTempo(90);
    const p90 = await period('bar1-90', 8);
    const bpm174 = await setTempo(174);
    await func(true);
    const down174 = await funcSteps(-1, 1); // 2 bars
    await func(false);
    const p174 = await period('bar2-174', 8);
    await setTempo(120);
    await func(true);
    await funcSteps(1, 1); // 1 bar
    await func(false);
    const len = await turnTo('ENC F', 32, 64 << 8); // LEN 64: about half the sample is the loop
    const pLen = await period('bar1-120-len64', 7);

    // 4b. the border: a plain turn of a bar length goes back to the free range at the speed it plays, one fine step up; the loop keeps its period
    const leave = (await turn('ENC G', 1, { untilWrite: true })).at(-1);
    const pLeave = await period('free-from-bar1-120-len64', 7);

    // 5. p-lock on page 2: grid recording, TRIG 1 held, FUNC + G steps the lock by bar lengths (core/plock-class-step calls the same class step)
    await ui.tap('RECORD', 200);
    await ui.tap('TRIG 1', 200);
    await c.inputButton(button('TRIG 1'), true);
    await ui.settle(200);
    const lockPlain = await turn('ENC G', 1, { untilWrite: true, lock: true });
    console.log(`XSP plain lock ${JSON.stringify(lockPlain)}`);
    await func(true);
    const lock = await funcSteps(1, 1, true); // from the plain lock (a fine step above 1 bar's speed): 1/2 bar
    await func(false);
    await c.inputButton(button('TRIG 1'), false);
    await ui.settle(300);
    // page 2 (the SRC taps of step 3 left it there) while the trig is held shows the step's locks: SPEED's bar length, then the TUNE lock that
    // FUNC + A makes
    await ui.settle(2500, 'the stock header and labels settle');
    const page2Base = await shot('page2-base');
    await c.inputButton(button('TRIG 1'), true);
    await ui.settle(300);
    const page2Held = await shot('page2-held-spd');
    await c.inputButton(button('FUNC'), true);
    await ui.settle(100);
    await bounded(() => c.inputTurn(encoder('ENC A'), 1));
    await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
    const tuneLock = (await turn('ENC A', 1, { untilWrite: true, lock: true })).at(-1);
    await c.inputButton(button('FUNC'), false);
    await ui.settle(300);
    const page2HeldTune = await shot('page2-held-tune');
    await c.inputButton(button('TRIG 1'), false);
    await ui.settle(2500, 'the stock header and labels settle');
    const page2Released = await shot('page2-released');
    // the plain lock edit of the 1/2 bar lock leaves it at its speed; then FUNC + A still locks TUNE (back down an octave)
    await c.inputButton(button('TRIG 1'), true);
    await ui.settle(300);
    const lockLeave = (await turn('ENC G', 1, { untilWrite: true, lock: true })).at(-1);
    await c.inputButton(button('FUNC'), true);
    await ui.settle(100);
    await bounded(() => c.inputTurn(encoder('ENC A'), -1));
    await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
    const tuneBack = (await turn('ENC A', -1, { untilWrite: true, lock: true })).at(-1);
    await c.inputButton(button('FUNC'), false);
    await c.inputButton(button('TRIG 1'), false);
    await ui.settle(300);
    // the other order: FUNC + G locks a bar length, FUNC let go, a plain G edit with the trig still held; then FUNC + A (recorded)
    await c.inputButton(button('TRIG 1'), true);
    await ui.settle(300);
    await func(true);
    const lock2 = await funcSteps(1, 1, true);
    await func(false);
    const lockLeave2 = (await turn('ENC G', 1, { untilWrite: true, lock: true })).at(-1);
    await c.inputButton(button('TRIG 1'), false);
    await ui.settle(2500, 'the stock header and labels settle');
    await c.inputButton(button('TRIG 1'), true);
    await ui.settle(300);
    await c.inputButton(button('FUNC'), true);
    await ui.settle(100);
    await bounded(() => c.inputTurn(encoder('ENC A'), 1));
    await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
    const tuneAfter = (await turn('ENC A', 1, { untilWrite: true, lock: true })).at(-1);
    await c.inputButton(button('FUNC'), false);
    await c.inputButton(button('TRIG 1'), false);
    await ui.settle(300);
    await ui.tap('RECORD', 200);

    // 6. the top of a plain turn: fast turns stop at the last free value (+57), never in the bar lengths (only FUNC enters them)
    const tops: number[] = [];
    for (let i = 0; i < 12 && tops.at(-1) !== FREE_TOP; i++) {
      const w = await turn('ENC G', 16, { events: 10, gapMs: 30 });
      if (!w.length && tops.length) break;
      tops.push(...w.map((x) => x.value));
    }
    const topMost = Math.max(...tops);
    const atTop = await turn('ENC G', 16, { events: 5, gapMs: 30 });

    const report = {
      speedCode, first, slowSteps, fastStep, play, bpm120, up, down, back, p120, bpm90, p90, bpm174, down174, p174, len, pLen, leave, pLeave, lockPlain,
      lock, lockLeave, tuneLock, tuneBack, lock2, lockLeave2, tuneAfter, topMost, atTop, tempoWord: tempoAt,
    };
    record(artifacts, 'speed', report);
    const why = JSON.stringify(report);
    console.log(`XSP ${why}`);

    expect(slowSteps.every((s) => s > 0 && s < 256), `a slow turn moves in fine steps (below one unit): ${why}`).toBe(true);
    expect(slowSteps.length, `slow events write: ${why}`).toBeGreaterThan(1);
    expect(fastStep, `fast turns move further than slow ones: ${why}`).toBeGreaterThan(Math.max(...slowSteps));
    expect(page1Plain, 'page 1 draws').toBeTruthy();
    expect(play, `PLAY FWD.L: ${why}`).toBe(2 << 8);
    expect(bpm120).toBe(120);
    expect(up, `FUNC + G from ~1x: 1/2 bar: ${why}`).toEqual([bar(4)]);
    expect(down, `FUNC - G: 1, 2, 4 bars, then held (8 bars needs 0.125x): ${why}`).toEqual([bar(3), bar(2), bar(1), bar(1)]);
    expect(back, `FUNC + G: 2 bars, 1 bar: ${why}`).toEqual([bar(2), bar(3)]);
    expect(page1Bar, 'the label shows the bar length').not.toBe(page1Plain);
    const near = (got: number, want: number, what: string) =>
      expect(Math.abs(got / want - 1), `${what}: ${got.toFixed(4)} s against ${want.toFixed(4)} s: ${why}`).toBeLessThan(0.015);
    near(p120.mean, 2, '1 bar at 120 BPM');
    expect(bpm90).toBe(90);
    near(p90.mean, (4 * 60) / 90, '1 bar at 90 BPM (the stored bar length follows the tempo)');
    expect(bpm174).toBe(174);
    expect(down174, `FUNC - G at 174 BPM: 2 bars: ${why}`).toEqual([bar(2)]);
    near(p174.mean, (2 * 4 * 60) / 174, '2 bars at 174 BPM');
    expect(len, `LEN 64: ${why}`).toBe(64 << 8);
    near(pLen.mean, 2, '1 bar at 120 BPM with LEN 64 (the bar length follows the region)');
    expect(leave!.value, `a plain turn of 1 bar goes to the free range: ${why}`).toBeLessThan(SYNC << 8);
    const fromBar = leave!.value - freeWord(64 << 8, 1);
    expect(fromBar > -8 && fromBar < 64, `at 1 bar's speed plus one fine step (${fromBar.toFixed(1)}): ${why}`).toBe(true);
    near(pLeave.mean, 2, 'the free value from 1 bar keeps the loop period (no jump)');
    expect(lockPlain.at(-1)?.code, `trig + G locks SPEED: ${why}`).toBe(speedCode);
    expect(lock, `trig + FUNC + G locks 1/2 bar from the plain lock (just above 1 bar): ${why}`).toEqual([bar(4)]);
    expect(lockLeave!.code, `trig + G locks SPEED: ${why}`).toBe(speedCode);
    const fromLock = lockLeave!.value - freeWord(64 << 8, 0.5);
    expect(lockLeave!.value < SYNC << 8 && fromLock > -8 && fromLock < 64, `trig + G leaves the 1/2 bar lock at its speed (${fromLock.toFixed(1)}): ${why}`).toBe(true);
    expect(topMost, `fast plain turns stop at +57: ${why}`).toBe(FREE_TOP);
    expect(atTop.every((w) => w.value === FREE_TOP), `more turns at the top stay there: ${why}`).toBe(true);
    expect(tuneLock?.value, `trig + FUNC + A locks +12 semitones: ${why}`).toBe(0x4c00);
    expect(tuneBack?.value, `after the plain SPD lock edit, trig + FUNC + A locks TUNE back down an octave: ${why}`).toBe(0x4000);
    expect(lockLeave2!.value < SYNC << 8, `trig + G leaves the 1/4 bar lock: ${why}`).toBe(true);
    // tuneAfter (FUNC + A after FUNC + G and a plain G edit with the trig held) is recorded, not asserted: in 2 of 3 emulator runs it wrote no lock
    // (open; the other order, tuneBack, always does)
    expect(page2Held, 'page 2 shows the held step\'s SPEED lock').not.toBe(page2Base);
    expect(page2HeldTune, 'page 2 follows the TUNE lock while the trig is held').not.toBe(page2Held);
    // the canvas below the header row (rows 16 .. 63: bytes 0 .. 5 of each 8-byte column)
    const body = (hex: string) => hex.match(/.{16}/g)!.map((col) => col.slice(0, 12)).join('');
    expect(body(page2Released), 'page 2 shows the base values again after the release').toBe(body(page2Base));
    await session.expectNoFault('speed');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
