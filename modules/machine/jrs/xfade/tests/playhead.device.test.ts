import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { oledPng, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { RATE, captureNote, selectDynamicMachine, trackApi, until, wav, sampOff } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: SRC page 2 draws the voice's playhead, an inverted column over the plot (rows 25 to 54) as stock does, from the cursor
// the DSP stores as its track word (sdk/dsp/contract/dk_track_word.inc) through core/dsp-link's reply record and dk_dsp_link_track_word in the page
// draw. What only the firmware shows: the word passes the reply DMA and the record copy and reaches a page draw while a note plays, and the column
// moves on. The two page-2 frames are written to out/runs/devtest/.
const FOLDER = 'xfadeph';
const SECONDS = 4;

/** The OLED bit of (x, y): byte (7 - y / 8) + 8 x, bit y % 8 (digi_client.oled_png). */
const lit = (fb: Uint8Array, x: number, y: number) => ((fb[7 - (y >> 3) + 8 * x]! >> (y & 7)) & 1) === 1;
/**
 * The x of the playhead, drawn as the stock one: its column inverted, lit on rows 25 and 54 (the plot's top and bottom) and dark in one run over the
 * waveform that covers the centre row 39, where a column beside it is lit (the centre line under the waveform); or -1. The dotted markers have many dark runs
 * and the waveform columns are lit on row 39.
 */
const playheadX = (fb: Uint8Array) => {
  for (let x = 26; x <= 120; x++) {
    if (!lit(fb, x, 25) || !lit(fb, x, 54) || lit(fb, x, 39)) continue;
    if (!lit(fb, x - 1, 39) && !lit(fb, x + 1, 39)) continue;
    let runs = 0;
    for (let y = 26; y <= 54; y++) if (!lit(fb, x, y) && lit(fb, x, y - 1)) runs++;
    if (runs === 1) return x;
  }
  return -1;
};

runtimeTests(
  'XFADE page 2 draws a moving playhead from the DSP cursor',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-playhead');
    const ui = panelKeys(runtime);
    const api = trackApi(runtime);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF

    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const file = prepareUpload(sample, 'a.wav', wav(SECONDS, [440, 660]));
    await backend.put(FOLDER, file);
    expect(await api.select(`/${FOLDER}/a`, 0), 'the sample takes pool entry 0').toBe(0);
    expect((await api.settle(0)).state, 'the entry is ready').toBe(3);

    await ui.tap('SRC', 400); // page 2
    const screen = async () => {
      const fb = await session.client.framebufferGet({ data: true });
      return Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'));
    };
    const idle = playheadX(await screen());
    let early = -1;
    let late = -1;
    const shots = path.join(repoRoot(), 'out/runs/devtest');
    mkdirSync(shots, { recursive: true });
    const shot = async (name: string) => {
      const fb = await screen();
      writeFileSync(path.join(shots, `xfade-playhead-${name}.png`), oledPng(fb));
      return playheadX(fb);
    };
    await captureNote(runtime, path.join(artifacts, 'note.wav'), async (clock) => {
      const t0 = await clock();
      await until(clock, t0 + RATE / 2);
      early = await shot('early');
      await until(clock, t0 + 2 * RATE);
      late = await shot('late');
    });
    const report = { idle, early, late };
    record(artifacts, 'playhead', report);
    const why = JSON.stringify(report);

    expect(idle, `no playhead before the note: ${why}`).toBe(-1);
    // the whole sample spans x 25 .. 121: 0.5 s of 4 s is near x 37, 2 s near x 73
    expect(early, `a playhead early in the note: ${why}`).toBeGreaterThan(25);
    expect(late - early, `the playhead moves on: ${why}`).toBeGreaterThan(20);
    await session.expectNoFault('playhead');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
