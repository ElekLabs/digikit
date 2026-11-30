import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { button, encoder, oledPng, repoRoot, type Device } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { deviceProfile, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import type { TestRuntime } from '@digi/regression/support.ts';
import { RATE, captureNote, selectDynamicMachine, trackApi, until, wav, sampOff } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: knob A of the canvas pages is the track's stock TUNE (dk_page_bind_stock, src/stock_tune.h). What only the
// firmware shows: a turn of A on page 1 reaches the stock setter with the profile's TUNE code, FUNC + A snaps it to the next octave (the firmware's
// class step), and the adapter folds the new tune into the pitch of the played note. Page frames are written to out/runs/devtest/.
const FOLDER = 'xfadetn';
const HZ = 440;
/** Bound of 4-detent encoder events per gesture: the stock filter swallows the first counts of an idle control (finding 03). */
const MAX_EVENTS = 24;

/** The writes of the stock setter (`cf.param.fn.set_value`: obj, code, value) while A turns `dir`, 30 emulated ms between 4-detent events,
 * until one write. */
async function turnA(runtime: TestRuntime, d: Device, dir: 1 | -1): Promise<{ code: number; value: number }[]> {
  const c = runtime.session.client;
  const ui = panelKeys(runtime);
  await c.pcProbeClear();
  await c.pcProbeSet({ keep: 16, probes: [{ pc: portAnchorAddress(d, FIRMWARE[d], 'cf.param.fn.set_value'), label: 'set', stack: 4 }] });
  const hits = async () => (await c.pcProbeReport()).probes[0]!.hits;
  for (let i = 0; i < MAX_EVENTS && (await hits()).length === 0; i++) {
    await bounded(() => c.inputTurn(encoder('ENC A'), 4 * dir));
    await ui.settle(30, 'the gap between encoder events (the stock encoder scales by event rate)');
  }
  await ui.settle(100);
  const writes = (await hits()).map((h) => h.stack.map((x) => Number(x) >>> 0)).map((w) => ({ code: w[2]!, value: w[3]! & 0xffff }));
  await c.pcProbeClear();
  return writes;
}

/** The pitch of the held note: rising zero crossings of the left channel from 0.1 s to 0.4 s after the press, per second. */
async function noteHz(runtime: TestRuntime, file: string): Promise<number> {
  const cap = await captureNote(runtime, file, async (clock) => until(clock, (await clock()) + RATE / 2));
  const from = cap.pressedAt! + RATE / 10;
  const to = cap.pressedAt! + (RATE * 4) / 10;
  let n = 0;
  for (let i = from + 1; i < to; i++) if (cap.l[i - 1]! < 0 && cap.l[i]! >= 0) n++;
  return n / ((to - from) / RATE);
}

runtimeTests(
  'XFADE knob A turns the stock TUNE: the stock code, the octave snap and the pitch of the note',
  async (runtime) => {
    const { session, dk } = runtime;
    const d = session.options.device as Device;
    const tuneCode = (deviceProfile(d) as unknown as { modules: { knobs: { tune: number } } }).modules.knobs.tune;
    const artifacts = liveArtifacts(session, 'xfade-stock-tune');
    const ui = panelKeys(runtime);
    const api = trackApi(runtime);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF

    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'a.wav', wav(2, [HZ, HZ])));
    expect(await api.select(`/${FOLDER}/a`, 0), 'the sample takes pool entry 0').toBe(0);
    expect((await api.settle(0)).state, 'the entry is ready').toBe(3);

    const shots = path.join(repoRoot(), 'out/runs/devtest');
    mkdirSync(shots, { recursive: true });
    const shot = async (name: string) => {
      const fb = await session.client.framebufferGet({ data: true });
      const bytes = Uint8Array.from(Buffer.from(fb.data_b64 ?? '', 'base64'));
      writeFileSync(path.join(shots, `xfade-tune-${name}.png`), oledPng(bytes));
      return Buffer.from(bytes).toString('hex');
    };

    const before = await noteHz(runtime, path.join(artifacts, 'tune0.wav'));
    const page0 = await shot('page1-0');
    const fine = await turnA(runtime, d, 1);
    await session.client.inputButton(button('FUNC'), true);
    await ui.settle(100);
    // the first event with FUNC held arms the page turn's FUNC lead-in (a count of 4 on the encoder's timer); it writes nothing
    await bounded(() => session.client.inputTurn(encoder('ENC A'), 1));
    await ui.settle(600, 'the FUNC lead-in of the encoder runs out');
    const octave = await turnA(runtime, d, 1);
    await session.client.inputButton(button('FUNC'), false);
    await ui.settle(300);
    const page1 = await shot('page1-octave');
    const after = await noteHz(runtime, path.join(artifacts, 'tune12.wav'));
    await ui.tap('SRC', 400); // page 2: the mini TUNE shows the value
    await shot('page2-octave');
    const report = { tuneCode, fine, octave, before, after };
    record(artifacts, 'stock-tune', report);
    const why = JSON.stringify(report);

    expect(fine[0], `A writes the stock TUNE, up from 0: ${why}`).toMatchObject({ code: tuneCode });
    expect(fine[0]!.value, `A writes the stock TUNE, up from 0: ${why}`).toBeGreaterThan(0x4000);
    // the TUNE class step: the next octave above, the fine tune dropped (finding 160 section 3)
    expect(octave[0], `FUNC + A snaps to +12 semitones: ${why}`).toEqual({ code: tuneCode, value: 0x4c00 });
    expect(page1, 'page 1 redraws the stock TUNE widget').not.toBe(page0);
    expect(Math.abs(before / HZ - 1), `the note plays at the sample's pitch with TUNE 0: ${why}`).toBeLessThan(0.03);
    expect(Math.abs(after / before - 2), `TUNE +12 plays the note an octave up: ${why}`).toBeLessThan(0.06);
    await session.expectNoFault('stock-tune');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
