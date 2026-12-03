import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { readCapture, selectDynamicMachine, trackApi, wav, sampOff } from './xfade-support.ts';

// jrs/xfade note starts while the time stretch runs (SPEED +8) in the device-test image on the DT2 1.17 emulator. Two reports: a note from a
// TRIG key (KEYBOARD) had 32 silent samples and 32 ramping in where a sequencer trig had none, and the first note after a knob turn started
// one block early with its first block doubled. What only the firmware shows: the stock note paths (sequencer, MIDI, the track key, a
// KEYBOARD key) through core/voice-pool's note start to XFADE's voice, and a knob's word reaching the voice before or with the note. Each note
// is placed by the block core/voice-pool logged for its start (vp_log): every note must sound the same number of samples after that block,
// with the sequencer trig's first 96 samples and its level. Captures and the report: out/runs/xfade-note-start/.
const FOLDER = 'xfadens';
const OUT = path.join(repoRoot(), 'out/runs/xfade-note-start');
const HEAD = 96;

runtimeTests(
  'XFADE note starts with the time stretch on: a sequencer trig, a MIDI note, the track key, a KEYBOARD key and notes after a knob turn start alike',
  async (runtime) => {
    const { session, dk } = runtime;
    const c = session.client;
    const artifacts = liveArtifacts(session, 'xfade-note-start');
    const api = trackApi(runtime);
    const ui = panelKeys(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['vp_log_n', 'vp_log']);
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    // the other tracks muted (FUNC + TRIG): the project's other tracks have trigs on step 1, which PLAY sounds with track 1's trig (their mix
    // read as a sequencer trig 16 dB louder and a block earlier than a live note)
    for (let t = 2; t <= 16; t++) await runtime.ui.tap(`TRIG ${t}`, { until: { drained: true }, held: 'FUNC' });
    await ui.settle(2500);
    mkdirSync(OUT, { recursive: true });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    // 0.5 s: a 440 Hz sine at full level from its first frame (a start that is late, early, doubled or ramped shows in the first samples)
    await backend.put(FOLDER, prepareUpload(sample, 'sine.wav', wav(0.5, [440, 440], () => 1)));
    expect(await api.select(`/${FOLDER}/sine`, 0), 'the sine takes entry 0').toBe(0);
    expect((await api.settle(0)).state).toBe(3);

    const log = async () => {
      const n = await mem.cf(planSymbol(plan, 'vp_log_n'));
      const at = planSymbol(plan, 'vp_log');
      const out: { block: number; track: number; how: number }[] = [];
      for (let i = Math.max(0, n - 32); i < n; i++) {
        const o = at + (i % 32) * 8;
        const w1 = await mem.cf(o + 4);
        out.push({ block: (await mem.cf(o)) >>> 0, track: w1 >>> 24, how: w1 & 0xff });
      }
      return { n, out };
    };
    const key = async (k: string, ms: number) => {
      await c.inputButton(button(k), true);
      await ui.settle(ms, 'the key held');
      await c.inputButton(button(k), false);
    };
    const tail = () => ui.settle(1000, 'the note (0.42 s at +8) ends');
    const turn = async (enc: string, detents: number) => {
      await c.inputTurn(encoder(enc), detents);
      await ui.settle(150, 'the firmware takes the turn');
    };

    // a trig on step 1, then one note, so the first note of a capture is not the first after a key or knob action
    await ui.tap('RECORD', 100);
    await ui.tap('TRIG 1', 100);
    await ui.tap('RECORD', 100);
    await key('TRIG 1', 100);
    await tail();

    const cases: [string, () => Promise<void>][] = [
      ['sequencer', async () => {
        await ui.tap('PLAY', 100);
        await ui.tap('STOP', 100);
      }],
      ['midi', async () => {
        await sendNote(runtime, 1, 60, 100);
        await ui.settle(100, 'the note');
        await sendNoteOff(runtime, 1, 60);
      }],
      ['track key', () => key('TRIG 1', 100)],
      ['keyboard key', async () => {
        await ui.tap('KEYBOARD', 200);
        await key('TRIG 9', 100);
        await ui.tap('KEYBOARD', 200);
      }],
      ['key after XFD turned', async () => {
        await turn('ENC C', 1); // XFD: a knob word that changes (the first count of an idle encoder may be swallowed) and plays no part in FWD
        await turn('ENC C', 1);
        await ui.settle(300, 'the turns are taken');
        await key('TRIG 1', 100);
      }],
      ['key after SPEED turned', async () => {
        await turn('ENC G', 1);
        await ui.settle(300, 'the turn is taken');
        await key('TRIG 1', 100);
      }],
      ['key again', () => key('TRIG 1', 100)],
      ['sequencer after XFD turned', async () => {
        await turn('ENC C', 1); // XFD: a knob word that changes (the first count of an idle encoder may be swallowed) and plays no part in FWD
        await turn('ENC C', 1);
        await ui.settle(300, 'the turns are taken');
        await ui.tap('PLAY', 100);
        await ui.tap('STOP', 100);
      }],
    ];
    const tap = async () => (await c.call('pcm.tap', { action: 'report' })) as { window_rms: number[] };
    const heads: Record<string, number[][]> = {};
    /** Every case in one capture; each note placed by the block of its start in core/voice-pool's log. */
    const pass = async (name: string) => {
      const file = path.join(OUT, `note-starts-${name}.wav`);
      const n0 = (await log()).n;
      await c.call('pcm.tap', { action: 'start' });
      await c.call('pcm.tap', { action: 'capture', path: file });
      for (const [, run] of cases) {
        await expectPollEmulated(session, async () => (await tap()).window_rms.slice(-3).every((v) => v < 1e-4), (v) => expect(v).toBe(true), {
          emulatedMs: 60_000,
          intervalMs: 200,
        });
        await run();
        await tail();
      }
      await c.call('pcm.tap', { action: 'capture_stop' });
      const { n: n1, out } = await log();
      const all = out.slice(-(n1 - n0));
      const starts = all.filter((l) => l.track === 0);
      const x = readCapture(file).l;
      const on: number[] = []; // where the output leaves 100 ms below -60 dB
      let quiet = 4800;
      for (let i = 0; i < x.length; i++) {
        if (Math.abs(x[i]!) > 1e-3) {
          if (quiet >= 4800) on.push(i);
          quiet = 0;
        } else quiet++;
      }
      const headsOf = on.map((i) => Array.from(x.slice(i, i + HEAD)));
      const heads0 = headsOf;
      const peak = Math.max(...heads0[0]!.map(Math.abs));
      const delay = on.map((o, i) => o - 32 * (starts[i]?.block ?? 0));
      heads[name] = headsOf;
      return {
        on,
        starts: starts.map((s) => [s.block, s.how]),
        others: all.length - starts.length,
        delay: delay.map((d) => d - delay[0]!),
        diff: heads0.map((h) => Math.max(...h.map((v, i) => Math.abs(v - heads0[0]![i]!))) / peak),
        // the first block against the second: a doubled block repeats its 32 samples
        doubled: heads0.map((h) => Math.max(...h.slice(0, 32).map((v, i) => Math.abs(v - h[32 + i]!))) / peak),
        level: on.map((o) => Math.max(...Array.from(x.slice(o, o + 2400)).map(Math.abs))),
      };
    };
    const report: Record<string, unknown> = { names: cases.map(([n]) => n) };
    report.speed0 = await pass('speed0');
    // SPEED (knob G, Sound word 33) to about +8: the stretch runs; then one note (the first after the knob turns)
    for (let i = 0; i < 100 && Math.abs(((await mem.soundParam(0, 33)) >> 8) - 72) > 2; i++) {
      await turn('ENC G', Math.max(-8, Math.min(8, 72 - ((await mem.soundParam(0, 33)) >> 8))));
    }
    report.speedWord = await mem.soundParam(0, 33);
    expect(Math.abs(((report.speedWord as number) >> 8) - 72), 'SPEED about +8').toBeLessThanOrEqual(2);
    await key('TRIG 1', 100);
    await tail();
    report.speed8 = await pass('speed8');
    record(artifacts, 'xfade-note-start', report);
    writeFileSync(path.join(OUT, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    const why = JSON.stringify(report);
    console.info(`xfade-note-start: ${why}`);
    // (a) a note after a knob turn is the note of its path without one: the same samples, the same place after its block. (b) a live note (MIDI,
    // the track key, a KEYBOARD key) is the sequencer trig's note: the same samples, level and place after its block, as on the stock machine
    // (core/voice-pool's note-start test).
    const same = (p: string, r: Awaited<ReturnType<typeof pass>>, a: number, b: number) => {
      const ha = heads[p]![a]!;
      const hb = heads[p]![b]!;
      const top = Math.max(...hb.map(Math.abs), 1e-9);
      return { delay: r.delay[a]! - r.delay[b]!, head: Math.max(...ha.map((v, i) => Math.abs(v - hb[i]!))) / top, level: Math.abs(r.level[a]! - r.level[b]!) / r.level[b]! };
    };
    for (const p of ['speed0', 'speed8'] as const) {
      const r = report[p] as Awaited<ReturnType<typeof pass>>;
      expect(r.on.length, `${p}: every note sounds: ${why}`).toBe(cases.length);
      expect(r.starts.length, `${p}: every note has its start in the pool's log: ${why}`).toBe(cases.length);
      expect(r.others, `${p}: only track 1 starts notes (the other tracks are muted): ${why}`).toBe(0);
      const pairs: [number, number][] = [[4, 6], [5, 6], [1, 6], [2, 6], [3, 6], [0, 6], [7, 6]];
      for (const [a, b] of pairs) {
        const s = same(p, r, a, b);
        expect(s.delay, `${p}: ${cases[a]![0]} sounds as many samples after its block as ${cases[b]![0]}: ${why}`).toBe(0);
        expect(s.head, `${p}: ${cases[a]![0]} has the first ${HEAD} samples of ${cases[b]![0]}: ${why}`).toBeLessThan(0.01);
        expect(s.level, `${p}: ${cases[a]![0]} has the level of ${cases[b]![0]}: ${why}`).toBeLessThan(0.01);
      }
      for (const d of r.doubled) expect(d, `${p}: no first block is doubled: ${why}`).toBeGreaterThan(0.1);
    }
    await session.expectNoFault('note starts');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
