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
import type { TestRuntime } from '@digi/regression/support.ts';
import {
  RATE,
  amplitude,
  readCapture,
  sampOff,
  sampSlot,
  selectDynamicMachine,
  turnD,
  wav,
} from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: knob D is the track's stock SAMP (dk_page_bind_stock DK_PAGE_STOCK_SAMPLE, src/stock_sample.h), so
// the firmware's SourcePageView runs the stock ONESHOT flow (manual 9.7, 9.7.1, 13.6.1). What only the firmware shows: the same keys on
// XFADE (track 1) and on a stock ONESHOT track (track 2) give the same list screens and the same slot; TRIG previews the outlined sample
// with the list open; FUNC + YES reaches the stock ASSIGN SAMPLE browser, whose YES loads a +Drive file to the track and the pool; the
// DSP plays the slot of each note (src/dsp/stock_sample.inc), a p-locked one too. Frames go to out/runs/devtest/samp/.
const FOLDER = 'xfadesl';
const SHOTS = path.join(repoRoot(), 'out/runs/devtest/samp');
const TONES = [220, 440, 660, 880];
/** The list's columns (the sample list over the right part of the page; the left keeps the track's own glyphs and its name A01 / A02). */
const LIST_COLUMNS = [46, 128] as const;

async function frame(runtime: TestRuntime, name: string): Promise<Uint8Array> {
  const fb = await runtime.session.client.framebufferGet({ data: true });
  const bytes = Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'));
  mkdirSync(SHOTS, { recursive: true });
  writeFileSync(path.join(SHOTS, `${name}.png`), oledPng(bytes));
  return bytes;
}

/** The column-major OLED bytes of the list's columns (8 bytes a column), hex. */
const listPart = (fb: Uint8Array) => Buffer.from(fb.subarray(LIST_COLUMNS[0] * 8, LIST_COLUMNS[1] * 8)).toString('hex');

/** The amplitude of each test tone in 0.1 .. 0.4 s after `at` of the left channel. */
function tones(l: Float32Array, at: number): Record<number, number> {
  const out: Record<number, number> = {};
  for (const f of TONES) out[f] = amplitude(l, f, at + RATE / 10, at + (RATE * 4) / 10);
  return out;
}
const loudest = (t: Record<number, number>) => Number(Object.entries(t).sort((a, b) => b[1] - a[1])[0]![0]);

runtimeTests(
  'XFADE: knob D is the stock SAMP (list, preview, quick assign, p-lock) and matches a stock ONESHOT track',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-samp-list');
    const ui = panelKeys(runtime);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'a.wav', wav(1, [440, 440])));
    await backend.put(FOLDER, prepareUpload(sample, 'b.wav', wav(1, [660])));
    await selectDynamicMachine(runtime, artifacts); // track 1 is XFADE; track 2 keeps the stock ONESHOT
    await ui.settle(1500);
    const track = async (t: 0 | 1) => {
      await ui.chord('TRK', `TRIG ${t + 1}`);
      await ui.tap('FLTR', 300); // from another page SRC opens on its first page
      await ui.tap('SRC', 400);
    };
    /** PCM of `act` after 1.2 s of quiet (a note of an earlier step plays out); the frame where it starts and the left channel. */
    const capture = async (name: string, act: () => Promise<void>) => {
      await ui.settle(1200, 'earlier notes play out (the list stays open)');
      const file = path.join(artifacts, `${name}.wav`);
      await session.client.call('pcm.tap', { action: 'start' });
      await session.client.call('pcm.tap', { action: 'capture', path: file });
      try {
        await act();
      } finally {
        await session.client.call('pcm.tap', { action: 'capture_stop' });
      }
      const l = readCapture(file).l;
      const on = l.findIndex((v) => Math.abs(v) > 0.002);
      return { on, tones: on < 0 ? {} : tones(l, on) };
    };
    /** The note of TRIG `t + 1` (held 0.5 s): the tone amplitudes. */
    const note = async (name: string, t = 0) =>
      (
        await capture(name, async () => {
          await session.client.inputButton(button(`TRIG ${t + 1}`), true);
          await ui.settle(500, 'the note plays');
          await session.client.inputButton(button(`TRIG ${t + 1}`), false);
          await ui.settle(100);
        })
      ).tones;

    /** `n` events of `detents` on D, 30 emulated ms apart (a steady turn: the stock encoder drops slow single events), then a redraw. */
    const burst = async (n: number, detents: number) => {
      for (let i = 0; i < n; i++) await turnD(runtime, detents, 30);
      await ui.settle(400, 'the list redraws');
    };

    /** Turn D on the track's SRC page until YES leaves the track's SAMP at `target`: a turn opens the list and scrolls it. */
    const turnTo = async (t: 0 | 1, target: number) => {
      const seen: number[] = [];
      for (let i = 0; i < 16; i++) {
        const cur = await sampSlot(runtime, t);
        seen.push(cur);
        if (cur === target) return seen;
        await burst(2, cur < target ? 4 : -4);
        await ui.tap('YES', 400);
      }
      throw new Error(`track ${t + 1}: D does not reach slot ${target}: ${JSON.stringify(seen)}`);
    };

    // 1. The same keys on both tracks from the same slot: a turn of D takes both from OFF to slot 3 (the list opens, scrolls, YES
    // selects); then PUSH D opens the list on the slot, DOWN DOWN scroll it, YES selects; PUSH D opens it again and NO leaves.
    const side: Record<string, { list: string[]; yes: number; no: number; turned: number[] }> = {};
    for (const t of [0, 1] as const) {
      await track(t);
      await sampOff(runtime, t);
      const turned = await turnTo(t, 3);
      await ui.settle(800);
      const list: string[] = [];
      await ui.tap('PUSH D', 500);
      list.push(listPart(await frame(runtime, `t${t + 1}-open`)));
      await ui.tap('DOWN', 300);
      list.push(listPart(await frame(runtime, `t${t + 1}-down`)));
      await ui.tap('DOWN', 300);
      list.push(listPart(await frame(runtime, `t${t + 1}-down2`)));
      await ui.tap('YES', 600);
      const yes = await sampSlot(runtime, t);
      await frame(runtime, `t${t + 1}-yes`);
      await ui.tap('PUSH D', 500);
      list.push(listPart(await frame(runtime, `t${t + 1}-again`)));
      await ui.tap('NO', 600);
      side[t] = { list, yes, no: await sampSlot(runtime, t), turned };
    }
    const why = JSON.stringify({ xfade: [side[0]!.yes, side[0]!.no], oneshot: [side[1]!.yes, side[1]!.no] });
    expect(side[0]!.yes, `DOWN DOWN and YES select slot 5: ${why}`).toBe(5);
    expect(side[0]!.yes, `XFADE and ONESHOT select the same slot: ${why}`).toBe(side[1]!.yes);
    expect(side[0]!.no, `NO leaves without selecting: ${why}`).toBe(side[0]!.yes);
    expect(side[1]!.no, `NO leaves without selecting (ONESHOT): ${why}`).toBe(side[1]!.yes);
    side[0]!.list.forEach((l, i) => expect(l, `list frame ${i}: XFADE draws the stock list as ONESHOT does`).toBe(side[1]!.list[i]));

    // The second SRC page of each: PUSH D opens the same list there, UP and YES select slot 4 on both.
    const page2: Record<string, { list: string; yes: number }> = {};
    for (const t of [0, 1] as const) {
      await track(t);
      await ui.tap('SRC', 400);
      await frame(runtime, `t${t + 1}-page2`);
      await ui.tap('PUSH D', 500);
      await ui.tap('UP', 300);
      const list = listPart(await frame(runtime, `t${t + 1}-page2-list`));
      await ui.tap('YES', 600);
      page2[t] = { list, yes: await sampSlot(runtime, t) };
    }
    const why2 = JSON.stringify({ xfade: page2[0]!.yes, oneshot: page2[1]!.yes });
    expect(page2[0]!.yes, `page 2: UP and YES select slot 4 on XFADE: ${why2}`).toBe(4);
    expect(page2[0]!.yes, `page 2: the same slot as ONESHOT: ${why2}`).toBe(page2[1]!.yes);
    expect(page2[0]!.list, 'page 2: XFADE draws the stock list as ONESHOT does').toBe(page2[1]!.list);

    // 2. The note of each track plays the selected slot: XFADE's loudest tone is ONESHOT's.
    await track(0);
    const xfadeNote = await note('xfade-selected', 0);
    await track(1);
    const oneshotNote = await note('oneshot-selected', 1);
    const notes = { xfadeNote, oneshotNote };
    expect(Math.max(...Object.values(xfadeNote)), `XFADE plays the selected slot: ${JSON.stringify(notes)}`).toBeGreaterThan(0.005);
    expect(loudest(xfadeNote), `XFADE plays the same sample as ONESHOT: ${JSON.stringify(notes)}`).toBe(loudest(oneshotNote));

    // 3. Quick assign on XFADE: list, FUNC + YES (the stock ASSIGN SAMPLE browser), to the +Drive folder, b (660 Hz), YES loads it to the
    // track and the pool (into the track's slot, as the browser's title says).
    await track(0);
    const before = await sampSlot(runtime, 0);
    await burst(1, 4);
    await ui.chord('FUNC', 'YES');
    await ui.settle(800);
    const browser = listPart(await frame(runtime, 'assign-browser'));
    for (let i = 0; i < 12; i++) await ui.tap('UP', 120);
    await ui.tap('DOWN', 150); // the root: factory, then this test's folder
    await ui.tap('YES', 600);
    await frame(runtime, 'assign-folder');
    await ui.tap('DOWN', 150); // a, b
    await ui.tap('YES', 1500);
    await frame(runtime, 'assign-done');
    for (let i = 0; i < 3; i++) await ui.tap('NO', 300);
    await track(0);
    const assigned = await sampSlot(runtime, 0);
    const assignedNote = await note('assigned', 0);
    const qa = JSON.stringify({ before, assigned, assignedNote, browser: browser.length });
    expect(assigned, `the stock browser assigns into the track's slot (ASSIGN SAMPLE > its slot): ${qa}`).toBe(before);
    expect(loudest(assignedNote), `XFADE plays the assigned +Drive file b (660 Hz): ${qa}`).toBe(660);

    // 4. Preview: with the list open and the next slot outlined, TRIG 1 auditions the outlined sample and the track keeps its slot.
    await ui.tap('PUSH D', 500);
    await ui.tap('DOWN', 300); // the outline on the next slot, 5 (1-sine220 of the fixture project)
    await frame(runtime, 'preview-list');
    const preview = await note('preview', 0);
    await ui.tap('NO', 600);
    const pv = JSON.stringify({ preview, slot: await sampSlot(runtime, 0) });
    expect(Math.max(...Object.values(preview)), `TRIG previews with the list open: ${pv}`).toBeGreaterThan(0.002);
    expect(loudest(preview), `the preview is the outlined sample (1-sine220), not the track's b: ${pv}`).toBe(220);
    expect(await sampSlot(runtime, 0), `the preview selects nothing: ${pv}`).toBe(assigned);

    // 5. A p-lock of SAMP: grid recording, TRIG 1 held, D turned down; the pattern's step 1 plays the locked slot, a plain TRIG still b.
    await ui.tap('RECORD', 400);
    await session.client.inputButton(button('TRIG 1'), true);
    await ui.settle(300);
    await burst(6, -4);
    await frame(runtime, 'plock');
    await session.client.inputButton(button('TRIG 1'), false);
    await ui.settle(300);
    await ui.tap('RECORD', 400);
    const { on, tones: locked } = await capture('plock', async () => {
      await ui.tap('PLAY', 50);
      await ui.settle(700, 'step 1 plays');
      await ui.tap('STOP', 50);
      await ui.tap('STOP', 50);
    });
    const plain = await note('plain', 0);
    const pl = JSON.stringify({ on, locked, plain, slot: await sampSlot(runtime, 0) });
    expect(on, `step 1 sounds: ${pl}`).toBeGreaterThanOrEqual(0);
    expect(loudest(locked), `step 1 plays its p-locked slot, not b: ${pl}`).not.toBe(660);
    expect(loudest(plain), `the track's own slot is still b: ${pl}`).toBe(660);
    expect(await sampSlot(runtime, 0), `the p-lock leaves the track's SAMP: ${pl}`).toBe(assigned);

    record(artifacts, 'samp-list', { side: { xfade: side[0]!.yes, oneshot: side[1]!.yes }, notes, qa, pv, pl });
    await session.expectNoFault('stock samp');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
