import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, oledPng, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { RATE, amplitude, readCapture, sampSlot, selectDynamicMachine, turnD, wav } from './xfade-support.ts';

// jrs/xfade in the device-test image on the DT2 1.17 emulator: pattern changes while the sequencer plays, against a stock ONESHOT track with the
// same trigs. Pattern A01: XFADE on track 1 (a 40 ms 523 Hz file in its stock slot) and the stock ONESHOT on track 2 (a 40 ms 784 Hz file), both
// with trigs on steps 1 to 15; the other tracks are muted. A02 is A01 without trigs and with the stock machine on track 1 (another kit: track 1's
// machine type goes 16 -> 0 -> 16 at each change); A03 is A01 without trigs (the same kit). What only the firmware shows: the kit that follows the
// pattern, DIRECT JUMP's change on the next step and the stock change at the pattern end, STOP / PLAY, a tap tempo. Every scenario holds XFADE's
// notes to the stock track's: the same onsets (within 6 ms), and notes of A after the last change. Frames and WAVs: out/runs/xfade-jump/.
const SHOTS = path.join(repoRoot(), 'out/runs/xfade-jump');
const FOLDER = 'xfadejp';
const HZ = { xfade: 523, stock: 784 } as const;
const HOP = RATE / 500; // 2 ms
const ON = 0.004;
const MATCH = (6 * RATE) / 1000;

/** The frames where a note of `hz` starts: its band amplitude (4 ms windows every 2 ms) crosses ON after 6 ms below it. */
function onsets(l: Float32Array, hz: number): number[] {
  const out: number[] = [];
  let quiet = 3;
  for (let at = 0; at + 2 * HOP <= l.length; at += HOP) {
    if (amplitude(l, hz, at, at + 2 * HOP) > ON) {
      if (quiet >= 3) out.push(at);
      quiet = 0;
    } else quiet++;
  }
  return out;
}

/** Onsets of `a` with no onset of `b` within MATCH. */
const unmatched = (a: number[], b: number[]) => a.filter((t) => !b.some((u) => Math.abs(u - t) <= MATCH));

runtimeTests(
  'XFADE plays like a stock ONESHOT track across pattern changes with another kit (DIRECT JUMP on and off), STOP / PLAY and fast picks',
  async (runtime) => {
    const { session } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-jump');
    const ui = panelKeys(runtime);
    mkdirSync(SHOTS, { recursive: true });
    const shot = async (name: string) => {
      const fb = await session.client.framebufferGet({ data: true });
      writeFileSync(path.join(SHOTS, `${name}.png`), oledPng(Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'))));
    };
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['dj_on']);
    const jump = (on: boolean) => session.client.call('mem.cf.write', { addr: planSymbol(plan, 'dj_on'), hex: on ? '01' : '00' });
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: runtime.dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    // 40 ms tones with a 5 ms fade at each end: a (XFADE) and b (ONESHOT)
    const tone = (hz: number) => wav(0.04, [hz, hz], (n, all) => Math.min(1, n / 240, (all - n) / 240));
    await backend.put(FOLDER, prepareUpload(sample, 'a.wav', tone(HZ.xfade)));
    await backend.put(FOLDER, prepareUpload(sample, 'b.wav', tone(HZ.stock)));

    const track = async (t: number) => {
      await ui.chord('TRK', `TRIG ${t}`);
      await ui.tap('FLTR', 300); // from another page SRC opens on its first page
      await ui.tap('SRC', 400);
    };
    const pattern = async (n: number) => {
      await runtime.ui.tap(`TRIG ${n}`, { until: { drained: true }, held: 'PTN' });
      await ui.settle(300);
    };
    /** The selected track's stock SAMP to a slot of at least `least` and not `avoid` (a turn of D opens the list, YES selects), then the test's file `file`
     * into that slot by quick assign (FUNC + YES, the test's folder, the file, YES). */
    const assign = async (t: number, least: number, file: number, avoid = -1) => {
      const bad = (x: number) => x < least || x === avoid;
      for (let i = 0; i < 12 && bad(await sampSlot(runtime, t - 1)); i++) {
        await turnD(runtime, 4, 30);
        await turnD(runtime, 4, 30);
        await ui.settle(300);
        await ui.tap('YES', 400);
      }
      const slot = await sampSlot(runtime, t - 1);
      expect(bad(slot), `track ${t} has a stock slot of its own: ${slot}`).toBe(false);
      await turnD(runtime, 4, 30); // the list again
      await ui.settle(300);
      await ui.chord('FUNC', 'YES');
      await ui.settle(800);
      for (let i = 0; i < 12; i++) await ui.tap('UP', 120);
      await ui.tap('DOWN', 150); // the root: factory, then this test's folder
      await ui.tap('YES', 600);
      for (let i = 0; i < file; i++) await ui.tap('DOWN', 150);
      await ui.tap('YES', 1500);
      await shot(`assigned-${t}`);
      for (let i = 0; i < 3; i++) await ui.tap('NO', 300);
      await track(t);
      expect(await sampSlot(runtime, t - 1), `track ${t}: the file went into the track's slot`).toBe(slot);
      return slot;
    };
    /** FUNC + SRC: machine row `row` of the list on the selected track (0: the first stock machine). */
    const machine = async (row: number) => {
      await ui.tap('NO');
      await runtime.ui.tap('SRC', { until: { drained: true }, held: 'FUNC' });
      await ui.settle(205);
      for (let i = 0; i < 16; i++) await ui.tap('UP');
      for (let i = 0; i < row; i++) await ui.tap('DOWN');
      await ui.tap('YES', 300);
      await ui.tap('YES', 300);
    };
    const ptnCombo = async (key: string) => {
      await session.client.inputButton(button('PTN'), true);
      try {
        await ui.settle(100);
        await ui.chord('FUNC', key);
      } finally {
        await session.client.inputButton(button('PTN'), false);
      }
      await ui.settle(200);
    };

    // A01: no trigs on tracks 1 and 2 (FUNC + PLAY clears the track), XFADE on 1, the stock ONESHOT on 2, the other tracks muted
    await ui.tap('RECORD', 400);
    for (const t of [1, 2]) {
      await ui.chord('TRK', `TRIG ${t}`);
      await ui.chord('FUNC', 'PLAY'); // grid recording: clear the track's trigs
    }
    await ui.tap('RECORD', 400);
    await track(1);
    await selectDynamicMachine(runtime, artifacts);
    await track(1);
    const slotA = await assign(1, 3, 0);
    await track(2);
    const slotB = await assign(2, 3, 1, slotA);
    for (let t = 3; t <= 16; t++) await runtime.ui.tap(`TRIG ${t}`, { until: { drained: true }, held: 'FUNC' });
    await ui.settle(300);
    // A02 and A03: A01 copied without trigs; A02's track 1 the stock machine (another kit)
    await ptnCombo('RECORD');
    await pattern(2);
    await ptnCombo('STOP');
    await pattern(3);
    await ptnCombo('STOP');
    await pattern(2);
    await track(1);
    await machine(0);
    await shot('a02');
    await pattern(1);
    await track(1);
    expect(await sampSlot(runtime), 'A01 keeps its slot').toBe(slotA);
    await ui.tap('RECORD', 400);
    for (const t of [1, 2]) {
      await ui.chord('TRK', `TRIG ${t}`);
      for (let s = 1; s <= 15; s++) await ui.tap(`TRIG ${s}`, 100);
    }
    await ui.tap('RECORD', 400);
    await shot('a01');

    /** PCM frames since the capture began (two floats a frame). */
    const capture = async (name: string, act: (now: () => Promise<number>) => Promise<void>) => {
      const file = path.join(SHOTS, `${name}.wav`);
      const floats = async () => ((await session.client.call('pcm.tap', { action: 'report' })) as { samples: number }).samples;
      await session.client.call('pcm.tap', { action: 'start' });
      await session.client.call('pcm.tap', { action: 'capture', path: file });
      const base = await floats();
      try {
        await act(async () => Math.floor(((await floats()) - base) / 2));
      } finally {
        await session.client.call('pcm.tap', { action: 'capture_stop' });
      }
      const l = readCapture(file).l;
      return { xfade: onsets(l, HZ.xfade), stock: onsets(l, HZ.stock) };
    };
    const report: Record<string, unknown> = {};
    const fails: string[] = [];
    /** PLAY, the picks (at `ms` after PLAY, pattern), STOP at `totalMs`; then A01 again. XFADE's onsets must be the stock track's, and the
     * stock track must sound after the last pick (A plays again). */
    const scenario = async (name: string, picks: [number, number][], totalMs: number) => {
      let last = 0;
      const ons = await capture(name, async (now) => {
        const play = await now();
        await runtime.ui.tap('PLAY', { until: { ms: 1, why: 'the transport starts' } });
        for (const [ms, n] of picks) {
          const wait = (play + (ms * RATE) / 1000 - (await now())) / (RATE / 1000);
          if (wait > 0) await ui.settle(wait, 'the pick time');
          await runtime.ui.tap(`TRIG ${n}`, { until: { ms: 1, why: 'the pick is queued' }, held: 'PTN' });
          last = await now();
        }
        const rest = (play + (totalMs * RATE) / 1000 - (await now())) / (RATE / 1000);
        if (rest > 0) await ui.settle(rest, 'the patterns play');
        await ui.tap('STOP', 50);
        await ui.tap('STOP', 50);
        await ui.settle(300, 'the last note ends');
      });
      await pattern(1);
      const ms = (x: number[]) => x.map((t) => Math.round((t * 1000) / RATE));
      const r = {
        xfade: ms(ons.xfade),
        stock: ms(ons.stock),
        lastPick: Math.round((last * 1000) / RATE),
        onlyXfade: ms(unmatched(ons.xfade, ons.stock)),
        onlyStock: ms(unmatched(ons.stock, ons.xfade)),
      };
      report[name] = r;
      const after = ons.stock.filter((t) => t > last).length;
      if (r.onlyStock.length || r.onlyXfade.length) fails.push(`${name}: XFADE differs from the stock track: ${JSON.stringify(r)}`);
      if (picks.length && !after) fails.push(`${name}: A is silent after the last pick: ${JSON.stringify(r)}`);
      if (ons.stock.length < 4) fails.push(`${name}: the stock track plays ${ons.stock.length} notes: ${JSON.stringify(r)}`);
    };

    // 1. DIRECT JUMP on: the same kit (A03) and another kit (A02), there and back
    await jump(true);
    await scenario('same-kit-jump', [[700, 3], [1500, 1]], 4000);
    await scenario('kit-jump', [[700, 2], [1500, 1]], 4000);
    await scenario('kit-jump-twice', [[500, 2], [900, 1], [1300, 2], [1700, 1]], 4000);
    // 2. DIRECT JUMP off: the stock change at the pattern's end (B queued at once, A queued while B plays)
    await jump(false);
    // (A01 is 64 steps of about 147 ms: B from about 9.4 s, A again from about 18.8 s)
    await scenario('kit-change', [[700, 2], [10400, 1]], 3 * 64 * 150);
    // 3. STOP / PLAY after a change to another kit: B while stopped, A again, PLAY; and B playing, STOP, A, PLAY
    await pattern(2);
    await pattern(1);
    await scenario('kit-stop-play', [], 3000);
    await jump(true);
    await scenario('kit-to-b', [[500, 2]], 1200);
    await scenario('kit-b-stop-a-play', [], 3000);
    // 4. A tap tempo near 210 BPM, ten fast picks 40 to 110 ms apart ending on A, with the same kit and with another kit
    await session.client.inputButton(button('FUNC'), true);
    try {
      for (let i = 0; i < 6; i++) await ui.tap('TEMPO', 255);
    } finally {
      await session.client.inputButton(button('FUNC'), false);
    }
    await ui.settle(300);
    await ui.tap('NO', 200);
    for (const [name, b] of [
      ['fast-same-kit', 3],
      ['fast-kit', 2],
    ] as const) {
      const picks: [number, number][] = [];
      for (let i = 0, ms = 300; i < 10; i++, ms += 40 + ((i * 7) % 8) * 10) picks.push([ms, i % 2 ? 1 : b]);
      await scenario(name, picks, 3000);
    }

    // 5. A02 reloaded (FUNC + NO: the project's saved A02, with its own tempo and kit): A's position after the return follows the time B
    // played at its tempo, for XFADE and the stock track alike (the hardware suite's "2 steps then silent")
    await pattern(2);
    await ui.chord('FUNC', 'NO');
    await ui.settle(500);
    await shot('a02-saved');
    await pattern(1);
    await scenario('saved-kit-jump', [[350, 2], [750, 1]], 3000);

    record(artifacts, 'xfade-jump', { slotA, slotB, report });
    writeFileSync(path.join(SHOTS, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    expect(fails, 'XFADE plays like the stock track after each change').toEqual([]);
    await session.expectNoFault('xfade jumps');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
