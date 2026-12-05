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
import { ProjectLog } from '@digi/regression/runtime/project-kit.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { RATE, peak, readCapture, sampSlot, selectDynamicMachine, turnD, wav, unitsTo } from './xfade-support.ts';

// jrs/xfade playing a looped break from a stock slot with an onset map, in the device-test image on the DT2 1.17 emulator (src/map.c,
// src/dsp/xfade.s). What only the firmware shows: a held note that starts while the module's scan job still reads the new sample, and the
// list reaching the voice through the link in the middle of the loop; the DSP's block handler with 32 PARA notes that all stretch from a
// mapped slot. (SPEED p-locked every 16th is held on the rig only: trigless locks could not be programmed from the panel keys here.) The break: 48 hits 125 ms apart (6 s), hit
// i a 10 ms burst of its own tone (900 + 300 (i mod 16) Hz), so each onset of the output names its hit: a doubled hit is the same hit twice
// in a row. The switch itself and the stretch with a list are held on the rig against the model (tests/rig/xfade.toml); the cache
// bucket and its eviction on the host (tests/test_map_cache.py). Captures and the report: out/runs/xfade-map/play/.
const FOLDER = 'xfademp';
const OUT = path.join(repoRoot(), 'out/runs/xfade-map/play');
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler
const BUDGET = 1e9 / 1500;
const HITS = 48;
const SPACING = 6000;
const TONES = Array.from({ length: 16 }, (_, i) => 900 + 300 * i);

/** The onsets of x from `from`: the level reaches half the peak, more than 1500 frames after it last did; each with the hit its tone names. */
function hits(x: Float32Array, from: number, to: number) {
  const top = peak(x, from, to);
  const out: { at: number; id: number }[] = [];
  let last = -Infinity;
  for (let i = Math.max(0, from); i < to; i++) {
    if (Math.abs(x[i]!) < 0.5 * top) continue;
    if (i - last > 1500) {
      const amp = TONES.map((hz) => {
        let [re, im] = [0, 0];
        for (let j = i; j < i + 480; j++) {
          re += x[j]! * Math.cos((2 * Math.PI * hz * j) / RATE);
          im -= x[j]! * Math.sin((2 * Math.PI * hz * j) / RATE);
        }
        return Math.hypot(re, im);
      });
      out.push({ at: i, id: amp.indexOf(Math.max(...amp)) });
    }
    last = i;
  }
  return out;
}
/** A doubled hit: the same hit twice in a row. A skipped one: a step of more than one hit (mod 16). */
const faults = (h: { id: number }[]) => ({
  doubled: h.filter((v, i) => i > 0 && v.id === h[i - 1]!.id).length,
  skipped: h.filter((v, i) => i > 0 && (v.id - h[i - 1]!.id + 16) % 16 > 1).length,
});

runtimeTests(
  'XFADE onset maps while playing: a note that starts before the scan ends takes the list cleanly, 32 stretching notes from a mapped slot fit the DSP block',
  async (runtime) => {
    const { session, dk } = runtime;
    const c = session.client;
    const artifacts = liveArtifacts(session, 'xfade-map-play');
    const ui = panelKeys(runtime);
    const mem = memory(session);
    mkdirSync(OUT, { recursive: true });
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['vp_voices', 'vp_para']);
    const usb = <T>(run: (d: typeof dk) => Promise<T>) => run(dk);
    const slotOf = (v: number) => v >>> 16;
    const report: Record<string, unknown> = {};
    const log = await ProjectLog.openBoot(usb, runtime.clock);
    await log.until('MOD_LOG', (e) => e.fields.msg === 'xmap done' && Number(e.fields.value) > 0, { withinMs: 240_000, what: 'the boot pool has its lists' });

    const turnTo = async (enc: string, word: number, unit: number, tol = 0) => {
      let d = 8;
      for (let i = 0; i < 200; i++) {
        d = unitsTo(await mem.soundParam(0, word), unit, d, word === 33);
        if (Math.abs(d) <= tol) break;
        await c.inputTurn(encoder(enc), Math.max(-8, Math.min(8, d)));
        await ui.settle(120, 'the firmware takes the turn');
      }
      return mem.soundParam(0, word);
    };
    const tap = async () => (await c.call('pcm.tap', { action: 'report' })) as { samples: number; window_rms: number[] };

    // XFADE on track 1, PLAY FWD.L (B = 2), SPEED about +16 (the stretch), AMP ADSR so a held note sounds on
    await selectDynamicMachine(runtime, artifacts);
    await ui.tap('SRC', 300);
    await ui.tap('SRC', 300); // page 1
    expect((await turnTo('ENC B', 26, 2)) >> 8, 'PLAY is FWD.L').toBe(2);
    const speedWord = await turnTo('ENC G', 33, 80, 1);
    const rate = 2 ** ((speedWord - 0x4000) / 8192);
    await sendCc(runtime, 1, 87, 127);
    await ui.settle(200, 'the AMP mode reaches the frame');

    // the break onto the +Drive; the list of knob D picks a slot past the boot pool's first ones, FUNC + YES loads the break there
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const hz = (n: number) => [TONES[Math.floor(n / SPACING) % 16]!, TONES[Math.floor(n / SPACING) % 16]!];
    await backend.put(FOLDER, prepareUpload(sample, 'break.wav', wav((HITS * SPACING) / RATE, hz, (n) => Math.exp(-(n % SPACING) / 480))));
    for (let i = 0; i < 12 && (await sampSlot(runtime, 0)) < 3; i++) {
      await turnD(runtime, 4, 30);
      await turnD(runtime, 4, 30);
      await ui.settle(300);
      await ui.tap('YES', 400);
    }
    const slot = await sampSlot(runtime, 0);
    await turnD(runtime, 4, 30);
    await ui.settle(300);
    await ui.chord('FUNC', 'YES');
    await ui.settle(800);
    for (let i = 0; i < 12; i++) await ui.tap('UP', 120);
    await ui.tap('DOWN', 150); // the root: factory, then this test's folder
    await ui.tap('YES', 600);

    // ---- a held note from the moment the break is loaded: the scan ends while it loops; the hits stay on time and none doubles ----------
    const file = path.join(OUT, 'before-scan.wav');
    await c.call('pcm.tap', { action: 'start' });
    await c.call('pcm.tap', { action: 'capture', path: file });
    const base = (await tap()).samples;
    const now = async () => Math.floor(((await tap()).samples - base) / 2);
    const mark = await log.mark();
    await ui.tap('YES', 100); // loads the break into the slot: its scan starts
    for (let i = 0; i < 3; i++) await ui.tap('NO', 30);
    await ui.settle(1500, 'the stock pool has the sample in its slot (a note before that plays what is loaded so far)');
    const pressed = await now();
    await sendNote(runtime, 1, 60, 100);
    await log.mark(); // the log up to the note
    const scannedEarly = log.all('MOD_LOG', (e) => e.fields.msg === 'xmap scan' && slotOf(Number(e.fields.value)) === slot, mark).length;
    const scan = await log.until('MOD_LOG', (e) => e.fields.msg === 'xmap scan' && slotOf(Number(e.fields.value)) === slot, {
      since: mark,
      withinMs: 60_000,
      what: `the break of slot ${slot} is scanned`,
    });
    const scanAt = await now();
    await expectPollEmulated(session, now, (v) => expect(v).toBeGreaterThanOrEqual(scanAt + 4 * RATE), { emulatedMs: 60_000, intervalMs: 100 });
    await sendNoteOff(runtime, 1, 60);
    await c.call('pcm.tap', { action: 'capture_stop' });
    expect(await sampSlot(runtime, 0), 'track 1 plays the break slot').toBe(slot);
    const x1 = readCapture(file).l;
    const h1 = hits(x1, pressed - 480, x1.length - RATE / 10);
    const want = SPACING / rate;
    const late = h1.slice(1).map((v, i) => (v.at - h1[i]!.at - want) / (RATE / 1000));
    report.beforeScan = {
      slot,
      rate,
      scannedBeforeTheNote: scannedEarly,
      onsets: Number(scan.fields.value) & 0xffff,
      scanAfterMs: ((scanAt - pressed) / RATE) * 1000,
      hits: h1.length,
      ...faults(h1),
      worstLateMs: Math.max(...late.map(Math.abs)),
    };
    let why = JSON.stringify(report.beforeScan);
    expect(scannedEarly, `the note starts before the scan of its slot ends: ${why}`).toBe(0);
    expect(Number(scan.fields.value) & 0xffff, `the scan finds the break's hits: ${why}`).toBe(HITS);
    expect(h1.length, `the loop plays on through the switch: ${why}`).toBeGreaterThan((4 * RATE) / want);
    expect((report.beforeScan as { doubled: number }).doubled, `no hit doubled: ${why}`).toBe(0);
    expect((report.beforeScan as { skipped: number }).skipped, `no hit skipped: ${why}`).toBe(0);
    for (const ms of late) expect(Math.abs(ms), `every hit on time, across the switch to the list: ${why}`).toBeLessThan(3);

    // ---- 16 voices and 32 PARA notes stretching from the mapped slot (SPEED about +16) -------------------------------------------------
    const poke = (name: string, v: number) => c.call('mem.cf.write', { addr: planSymbol(plan, name), hex: v.toString(16).padStart(2, '0') });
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
    const notes = async (list: number[], on: boolean) => {
      for (const n of list) {
        if (on) await sendNote(runtime, 1, n, 40);
        else await sendNoteOff(runtime, 1, n);
        await ui.settle(4, 'the next MIDI note in another block');
      }
    };
    const idle = await worst(40);
    const voices = (v: number[]) => c.call('mem.cf.write', { addr: planSymbol(plan, 'vp_voices'), hex: Buffer.from(v).toString('hex') });
    await voices([16, ...Array(15).fill(0xff)]); // VOICES 16 reserved on track 1, the other tracks DYN
    await poke('vp_para', 1);
    const all = [...Array(32).keys()].map((i) => 40 + i);
    await notes(all, true);
    const c32 = await worst(300);
    await notes(all, false);
    await ui.settle(1500, 'everything releases');
    await poke('vp_para', 0);
    await voices(Array(16).fill(1));
    report.dsp = { idle, thirtyTwoNotes: c32, budget: BUDGET };
    why = JSON.stringify(report.dsp);
    expect(c32.mean, `32 notes stretch (more than idle): ${why}`).toBeGreaterThan(idle.mean);
    expect(c32.max, `32 stretching notes from a mapped slot keep 10 % of the block: ${why}`).toBeLessThan(0.9 * BUDGET);

    record(artifacts, 'xfade-map-play', report);
    writeFileSync(path.join(OUT, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    console.info(`xfade-map-play: ${JSON.stringify(report)}`);
    await session.expectNoFault('xfade map play');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
