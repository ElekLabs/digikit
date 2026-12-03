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
import { ProjectLog } from '@digi/regression/runtime/project-kit.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { RATE, peak, readCapture, sampSlot, selectDynamicMachine, turnD, wav, unitsTo } from './xfade-support.ts';

// jrs/xfade's onset maps in the device-test image on the DT2 1.17 emulator (src/map.c). What only the firmware shows: the stock pool's
// slot keys and files reach the module's scan job (dk_sample_stock_key, dk_sample_stock_read on the loader's worker); the lists reach
// the DSP's `_xfade_map` through the link (dk_dsp_data_write) and the voices of two tracks take their sync points from one list; the
// cache files of the digikit store are read at the next boot, so no sample is scanned twice; and the DSP's block handler while the
// pool is scanned. The scan itself and the cache bucket are held on the host (tests/test_map_scan.py, tests/test_map_cache.py), the
// stretch with a list on the rig (tests/rig/xfade.toml). Captures and the report: out/runs/xfade-map/device/.
const FOLDER = 'xfademap';
const OUT = path.join(repoRoot(), 'out/runs/xfade-map/device');
const REC = 0x8000488c; // the DSP's reply record copy: word 0 the cycles of the DSP's last block handler
const BUDGET = 1e9 / 1500;
const CACHE = 'data/jrs/xfade/';
// The sample: hits at these frames (bursts of a 2.5 kHz sine, 10 ms decay); the fourth is a grace note at a third of the level, 15 ms
// before the fifth: a flam. The detector does not find a hit 15 ms after another; the scan does, and at a quarter of the speed the
// stretch then plays it on the grid, 60 ms after the grace note (without the list: 15 ms after it).
const HITS = [0, 9600, 19200, 28800, 29520, 38400];
const FRAMES = 48000;
const level = (n: number) => {
  let v = 0;
  HITS.forEach((h, i) => {
    if (n >= h) v = (i === 3 ? 0.35 : 1) * Math.exp(-(n - h) / 480);
  });
  return v;
};

/** The frames where a hit starts: the level reaches `part` of the capture's peak, more than 1500 frames after it last did. */
function onsets(x: Float32Array, from: number, part: number): number[] {
  const top = peak(x, from, x.length);
  const out: number[] = [];
  let last = -Infinity;
  for (let i = Math.max(0, from); i < x.length; i++) {
    if (Math.abs(x[i]!) < part * top) continue;
    if (i - last > 1500) out.push(i);
    last = i;
  }
  return out;
}

runtimeTests(
  'XFADE onset maps: the pool is scanned once, two tracks play from one list, the cache serves the next boot',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-map');
    const ui = panelKeys(runtime);
    const mem = memory(session);
    mkdirSync(OUT, { recursive: true });
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const usb = <T>(run: (d: typeof dk) => Promise<T>) => run(dk);
    const slotOf = (v: number) => v >>> 16;
    const report: Record<string, unknown> = {};
    const cycles = async (reads: number) => {
      let max = 0;
      for (let i = 0; i < reads; i++) {
        max = Math.max(max, await mem.cf(REC));
        await ui.settle(3, 'the next DSP blocks');
      }
      return max;
    };

    /** The pool has its lists: an `xmap done` that counts at least one, and no scan or cache hit for a second after it (the stock
     * pool loads its samples after the boot, so the module can be done with an empty pool first). Returns that event. */
    const settled = async (l: ProjectLog, what: string, since = 0) => {
      const isDone = (e: { fields: Record<string, unknown> }) => e.fields.msg === 'xmap done' && Number(e.fields.value) > 0;
      await l.until('MOD_LOG', isDone, { since, withinMs: 240_000, what });
      for (;;) {
        const before = l.all('MOD_LOG', () => true, since).length;
        await ui.settle(1000, 'the pool may still load');
        await l.mark();
        if (l.all('MOD_LOG', () => true, since).length === before) return l.all('MOD_LOG', isDone, since).at(-1)!;
      }
    };

    // ---- the boot's pool: every slot that holds a sample gets its list, each sample scanned once -----------------------------------
    let log = await ProjectLog.openBoot(usb, runtime.clock);
    const done1 = await settled(log, 'the first pool scan ends');
    const scans1 = log.messages('xmap scan');
    const first = log.all('MOD_LOG', (e) => e.fields.msg === 'xmap scan' || e.fields.msg === 'xmap hit')[0];
    report.boot1 = {
      mapped: Number(done1.fields.value),
      scanned: scans1.length,
      fromCache: log.messages('xmap hit').length,
      onsets: scans1.reduce((s, v) => s + (v & 0xffff), 0),
      seconds: first ? (done1.blocks - first.blocks) / 1500 : 0,
    };
    expect(log.messages('xmap fail'), 'no slot failed to read').toEqual([]);
    expect(Number(done1.fields.value), `every scanned slot has a list: ${JSON.stringify(report.boot1)}`).toBe(
      scans1.length + log.messages('xmap hit').length,
    );
    expect(new Set(scans1.map(slotOf)).size, 'no slot scanned twice').toBe(scans1.length);
    expect(scans1.length, 'the pool has samples').toBeGreaterThan(0);

    // ---- a new sample in a slot of track 1 (XFADE): the slot is scanned; track 2 (XFADE, the same slot) scans nothing ---------------
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'flam.wav', wav(FRAMES / RATE, [2500, 2500], level)));
    const track = async (t: number) => {
      await ui.chord('TRK', `TRIG ${t}`);
      await ui.tap('FLTR', 300);
      await ui.tap('SRC', 400);
    };
    const mark = await log.mark();
    await selectDynamicMachine(runtime, artifacts);
    await track(1);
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
    await ui.tap('YES', 1500);
    for (let i = 0; i < 3; i++) await ui.tap('NO', 300);
    const scanned = await log.until('MOD_LOG', (e) => e.fields.msg === 'xmap scan' && slotOf(Number(e.fields.value)) === slot, {
      since: mark,
      withinMs: 60_000,
      what: `the new sample of slot ${slot} is scanned`,
    });
    expect(Number(scanned.fields.value) & 0xffff, 'the scan finds the six hits, the flam among them').toBe(HITS.length);
    await track(2);
    await selectDynamicMachine(runtime, artifacts);
    await track(2);
    for (let i = 0; i < 4 && (await sampSlot(runtime, 1)) !== slot; i++) {
      const d = slot - (await sampSlot(runtime, 1));
      await ui.tap('PUSH D', 500);
      for (let j = 0; j < Math.abs(d); j++) await ui.tap(d > 0 ? 'DOWN' : 'UP', 150);
      await ui.tap('YES', 600);
    }
    expect(await sampSlot(runtime, 1), 'track 2 has the same slot').toBe(slot);
    await settled(log, 'the cache is written', mark);
    expect(log.messages('xmap scan', mark).filter((v) => slotOf(v) === slot).length, 'one scan for both tracks').toBe(1);
    expect(log.messages('xmap save', mark).length, 'the bucket of the new sample is written').toBeGreaterThan(0);

    // ---- both tracks at a quarter of the speed: the flam's main hit is on the grid (60 ms after the grace note), as only the list gives
    const speed = async (t: number, value: number) => {
      let d = 8;
      for (let i = 0; i < 200; i++) {
        d = unitsTo(await mem.soundParam(t, 33), value, d, true);
        if (Math.abs(d) <= 1) break;
        await session.client.inputTurn(encoder('ENC G'), Math.max(-8, Math.min(8, d)));
        await ui.settle(120, 'the firmware takes the turn');
      }
      const word = await mem.soundParam(t, 33);
      expect(Math.abs((word >> 8) - value), `SPEED reaches ${value}`).toBeLessThanOrEqual(1);
      return 2 ** ((word - 0x4000) / 8192);
    };
    // one capture for both notes: the speeds first, then a MIDI note on each track's channel, each after the output is silent
    const rates: number[] = [];
    for (const t of [0, 1]) {
      await track(t + 1);
      rates.push(await speed(t, 0));
    }
    const file = path.join(OUT, 'two-tracks-quarter.wav');
    const tap = async () => (await session.client.call('pcm.tap', { action: 'report' })) as { samples: number; window_rms: number[] };
    await session.client.call('pcm.tap', { action: 'start' });
    await session.client.call('pcm.tap', { action: 'capture', path: file });
    const base = (await tap()).samples;
    const now = async () => Math.floor(((await tap()).samples - base) / 2);
    const pressed: number[] = [];
    for (const t of [0, 1]) {
      await expectPollEmulated(
        session,
        async () => (await tap()).window_rms.slice(-3).every((v) => v < 1e-4),
        (v) => expect(v).toBe(true),
        { emulatedMs: 60_000, intervalMs: 200 },
      );
      pressed.push(await now());
      await sendNote(runtime, t + 1, 60, 100);
      const end = pressed[t]! + FRAMES / rates[t]! + RATE / 5;
      await expectPollEmulated(session, now, (v) => expect(v).toBeGreaterThanOrEqual(end), { emulatedMs: 120_000, intervalMs: 100 });
      await sendNoteOff(runtime, t + 1, 60);
    }
    await session.client.call('pcm.tap', { action: 'capture_stop' });
    await session.expectNoFault('both tracks played');
    const captured = readCapture(file);
    const loud = [0, 1, 2, 4, 5]; // (the grace note is below half the peak)
    for (const t of [0, 1]) {
      const from = pressed[t]! - 480;
      const to = t === 0 ? pressed[1]! - 480 : captured.l.length;
      const at = onsets(captured.l.subarray(0, to), from, 0.5);
      const late = at.map((f, i) => (f - at[0]! - (HITS[loud[i] ?? 0] ?? 0) / rates[t]!) / (RATE / 1000));
      const got = { rate: rates[t], hits: at.length, late };
      report[`track${t + 1}`] = got;
      const why = JSON.stringify(got);
      expect(got.hits, `track ${t + 1}: the five loud hits, once each: ${why}`).toBe(5);
      for (const ms of got.late) expect(Math.abs(ms), `track ${t + 1}: each hit on the grid, the flam's too: ${why}`).toBeLessThan(3);
    }

    // ---- the next boot: every list comes from the cache, nothing is scanned; only the module's own folder of the store is written ---
    const files1 = (await dk.list(CACHE)).map((e) => e.path).sort();
    expect(files1.length, 'the cache has buckets').toBeGreaterThan(0);
    for (const f of files1) expect(f, 'a bucket file of the module').toMatch(/^data\/jrs\/xfade\/map-[0-9a-f]{2}\.bin$/);
    await dk.restart();
    await dk.waitForBoot();
    log = await ProjectLog.openBoot(usb, runtime.clock);
    const done2 = await settled(log, 'the second boot has its lists');
    const hit2 = log.all('MOD_LOG', (e) => e.fields.msg === 'xmap hit');
    report.boot2 = {
      mapped: Number(done2.fields.value),
      scanned: log.messages('xmap scan').length,
      fromCache: hit2.length,
      seconds: hit2.length ? (done2.blocks - hit2[0]!.blocks) / 1500 : 0,
    };
    expect(log.messages('xmap scan'), `nothing is scanned again: ${JSON.stringify(report.boot2)}`).toEqual([]);
    expect(Number(done2.fields.value), 'the boot pool comes from the cache').toBe((report.boot1 as { mapped: number }).mapped);
    expect(hit2.length, 'every list is a cache hit').toBe(Number(done2.fields.value));
    // (a bucket whose most recently used entry changed is written again: the new sample of the first boot is in no slot now)
    expect(log.messages('xmap save').length, 'at most the buckets whose order changed are written').toBeLessThanOrEqual(1);

    // ---- buckets that are no buckets: their samples are scanned again; the DSP's block while the pool is scanned --------------------
    const idle = await cycles(60);
    for (const f of files1) await dk.put(f, Uint8Array.from({ length: 64 }, (_, i) => i));
    await dk.restart();
    await dk.waitForBoot();
    const busy = await cycles(200);
    log = await ProjectLog.openBoot(usb, runtime.clock);
    const done3 = await settled(log, 'the third boot scans again');
    const scans3 = log.all('MOD_LOG', (e) => e.fields.msg === 'xmap scan');
    report.boot3 = {
      mapped: Number(done3.fields.value),
      scanned: scans3.length,
      badBuckets: log.messages('xmap bad').length,
      seconds: scans3.length ? (done3.blocks - scans3[0]!.blocks) / 1500 : 0,
    };
    report.dsp = { idle, whileScanning: busy, budget: BUDGET };
    expect(scans3.length, `every sample is scanned again, once: ${JSON.stringify(report.boot3)}`).toBe((report.boot1 as { scanned: number }).scanned);
    expect(Number(done3.fields.value), 'and every slot has its list again').toBe((report.boot1 as { mapped: number }).mapped);
    expect(log.messages('xmap bad').length, 'a cut bucket is told').toBeGreaterThan(0);
    expect(busy, `the DSP's block does not grow while the pool is scanned: ${JSON.stringify(report.dsp)}`).toBeLessThan(idle + 0.02 * BUDGET);

    record(artifacts, 'xfade-map', report);
    writeFileSync(path.join(OUT, 'device-report.json'), `${JSON.stringify(report, null, 2)}\n`);
    console.info(`xfade-map: ${JSON.stringify(report)}`);
    await session.expectNoFault('xfade map');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
