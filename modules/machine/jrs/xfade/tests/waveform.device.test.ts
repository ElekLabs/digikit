import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { oledPng, pollUntil, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { sampSlot, selectDynamicMachine, turnD, wav } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: SRC page 2 draws the waveform of the track's stock SAMP slot (dk_sample_stock_peaks: core/sample-pool
// reads the slot's +Drive file in the background). What only the firmware shows: the stock slot's key names the file the overview is read
// from, and the page draw gets it. A sample of four parts (full, half, quarter, full level) in a stock slot of XFADE (track 1): the plot's
// columns follow the four levels. The stock ONESHOT on track 2 with the same slot is kept for the eye (the emulator's stock page draws no
// waveform). Frames: out/runs/xfade-wave/.
const SHOTS = path.join(repoRoot(), 'out/runs/xfade-wave');
const FOLDER = 'xfadewv';
/** The plot (global pixels): columns 26 to 120, rows 25 to 54, the centre line on row 39 (src/pages.c, read from the stock page). */
const X0 = 26;
const X1 = 120;
const Y0 = 25;
const Y1 = 54;

/** The OLED bit of (x, y): byte (7 - y / 8) + 8 x, bit y % 8 (digi_client.oled_png). */
const lit = (fb: Uint8Array, x: number, y: number) => ((fb[7 - (y >> 3) + 8 * x]! >> (y & 7)) & 1) === 1;
/** Each plot column's lit rows (the waveform's height over the centre line; a marker column is lit top to bottom and counts as such). */
const heights = (fb: Uint8Array) => {
  const h: number[] = [];
  for (let x = X0; x <= X1; x++) {
    let n = 0;
    for (let y = Y0 + 1; y < Y1; y++) if (lit(fb, x, y)) n++;
    h.push(n);
  }
  return h;
};

runtimeTests(
  'XFADE page 2 draws the waveform of the stock SAMP slot',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-wave');
    const ui = panelKeys(runtime);
    mkdirSync(SHOTS, { recursive: true });
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const level = (n: number, all: number) => [1, 0.5, 0.25, 1][Math.min(3, Math.floor((4 * n) / all))]!;
    await backend.put(FOLDER, prepareUpload(sample, 'w.wav', wav(1, [220], level)));

    const screen = async () => {
      const fb = await session.client.framebufferGet({ data: true });
      return Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'));
    };
    const shot = async (name: string) => {
      const fb = await screen();
      writeFileSync(path.join(SHOTS, `${name}.png`), oledPng(fb));
      return fb;
    };
    const track = async (t: number) => {
      await ui.chord('TRK', `TRIG ${t}`);
      await ui.tap('FLTR', 300);
      await ui.tap('SRC', 400);
    };
    await selectDynamicMachine(runtime, artifacts); // XFADE on track 1, the stock ONESHOT stays on track 2
    // XFADE: a slot from 3 up, then the file into it by quick assign (list, FUNC + YES, the folder, the file, YES)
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
    // ONESHOT on track 2: the same slot through its list
    await track(2);
    for (let i = 0; i < 4 && (await sampSlot(runtime, 1)) !== slot; i++) {
      const d = slot - (await sampSlot(runtime, 1));
      await ui.tap('PUSH D', 500); // the list on the track's slot; UP and DOWN move one slot
      for (let j = 0; j < Math.abs(d); j++) await ui.tap(d > 0 ? 'DOWN' : 'UP', 150);
      await ui.tap('YES', 600);
    }
    expect(await sampSlot(runtime, 1), 'ONESHOT has the same slot').toBe(slot);

    /** Page 2 of track `t` once its plot holds a waveform (the overview is read in the background): its frame. */
    const page2 = async (t: number, name: string) => {
      await track(t);
      await ui.tap('SRC', 400);
      const fb = await pollUntil(runtime.clock, screen, (f) => Math.max(...heights(f)) >= 8, {
        withinMs: 15000,
        intervalMs: 100,
        message: `track ${t}: page 2 draws a waveform`,
      });
      writeFileSync(path.join(SHOTS, `${name}.png`), oledPng(fb));
      return heights(fb);
    };
    // the stock page on the emulator draws the frame, the markers and the centre line but no waveform (its overview is not made there):
    // its frame is kept for the eye, and XFADE's plot is held to the sample's four levels
    await track(2);
    await ui.tap('SRC', 400);
    await ui.settle(2000);
    const oneshot = heights(await shot('oneshot-page2'));
    const xfade = await page2(1, 'xfade-page2');
    await shot('xfade-page2-after');
    // the four parts: the mean height of the middle of each quarter of the plot
    const parts = (h: number[]) =>
      [0, 1, 2, 3].map((q) => {
        const a = Math.round(((q + 0.25) * h.length) / 4);
        const b = Math.round(((q + 0.75) * h.length) / 4);
        return h.slice(a, b).reduce((s, v) => s + v, 0) / (b - a);
      });
    const report = { slot, oneshot: parts(oneshot), xfade: parts(xfade), heights: { oneshot, xfade } };
    record(artifacts, 'waveform', report);
    writeFileSync(path.join(SHOTS, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
    const why = JSON.stringify({ oneshot: report.oneshot, xfade: report.xfade });
    const [full, half, quarter, last] = report.xfade as [number, number, number, number];
    expect(Math.abs(full - last), `the two full parts are as high: ${why}`).toBeLessThanOrEqual(1);
    expect(full - half, `full is higher than half: ${why}`).toBeGreaterThan(2);
    expect(half - quarter, `half is higher than quarter: ${why}`).toBeGreaterThan(1);
    expect(quarter, `the quarter part is drawn: ${why}`).toBeGreaterThan(1);
    await session.expectNoFault('waveform');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
