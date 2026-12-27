import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { repoRoot } from '@digi/test-support';
import { startEmulator } from '@digi/test-support/device/start-emulator';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { peak } from '@digi/signal';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { expectNoGuardHits } from '@digi/regression/free-region-guard.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { daemonBinary, DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { dspWords } from '@digi/regression/runtime/dsp-state.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { highlightReplaceSlotOne } from '@digi/regression/runtime/flows/stock-sampler.ts';
import { stockPages } from '@digi/regression/runtime/fx-pages-ui.ts';
import { shot } from '@digi/regression/runtime/fx-shot.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { drainInputs } from '@digi/regression/runtime/input-drain.ts';
import { captureNote, pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { REDRAW } from '@digi/regression/runtime/panel-waits.ts';
import { alignedCompare, readPcm } from '@digi/regression/runtime/pcm-files.ts';
import { emulatorDk, pollEmulated } from '@digi/regression/runtime/waits.ts';
import { withWaitApi } from '@digi/regression/wait-api.ts';

// The digikit image with no content module on its card plays and draws as the untouched firmware does. Both sides are the same card and
// the same key script: a stock sound of the default project on track 1 (the firmware image alone cannot load a test machine), then the stock FX
// pages. The PCM is compared sample for sample from the onset on; the onset itself moves with the ColdFire's timing and is only recorded.
// Nothing below the device can show this: it is a statement about the two firmware images.

// The DSP's record of project sample slot 1 (DT2 1.17, finding 81): the sample's length in bytes is its third word.
const SLOT_ONE = 0x257810 + 0x14;
const TONE_FRAMES = 96_000;

/** A 2 s 330 Hz mono 16-bit tone. */
function toneWav(): Uint8Array {
  const wav = Buffer.alloc(44 + TONE_FRAMES * 2);
  wav.write('RIFF');
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(48000, 24);
  wav.writeUInt32LE(96000, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(TONE_FRAMES * 2, 40);
  for (let n = 0; n < TONE_FRAMES; n++)
    wav.writeInt16LE(Math.round(12000 * Math.sin((2 * Math.PI * 330 * n) / 48000)), 44 + n * 2);
  return wav;
}

/**
 * A device that plays samples from files has no sample loaded in its default project: put a tone on the +Drive over the sample transfer and give it
 * to project slot 1 in SAMPLING, which the default track 1 plays. Ends on the DSP's record of the slot.
 */
async function loadTone(runtime: TestRuntime): Promise<void> {
  const sample = await Sample.create(Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
  const backend = openSamples('stock-rpc', { session: runtime.dk, hashOf: (data) => sample.hash(data) });
  await backend.mkdir('parity');
  const prepared = prepareUpload(sample, 'tone.wav', toneWav());
  await backend.put('parity', prepared);
  expect((await backend.verify('parity', prepared)).ok, 'the tone is on the +Drive').toBe(true);
  const ui = panelKeys(runtime);
  await ui.chord('FUNC', 50); // DT2 SAMPLING (devices/digitakt-ii-leds.toml)
  for (let i = 0; i < 4; i++) await ui.tap('UP');
  await highlightReplaceSlotOne(runtime);
  await ui.tap('YES');
  for (let i = 0; i < 16; i++) await ui.tap('UP'); // +Drive root: FACTORY, parity
  await ui.tap('DOWN');
  await ui.tap('YES'); // the parity folder
  await ui.tap('YES'); // tone -> A001
  await pollEmulated(
    runtime.session,
    async () => (await dspWords(runtime.session, SLOT_ONE + 8, 1))[0]!,
    (bytes) => bytes === TONE_FRAMES * 2,
    { emulatedMs: 30_000, intervalMs: 50, message: 'the tone is loaded into sample slot 1' },
  );
  for (let i = 0; i < 4; i++) await ui.tap('NO');
}

/** The stock FX pages of track 1 (FX1, DEL, REV, CHO) and one note of its stock sound. */
async function stockSound(device: 'dt2' | 'dn2' | 'st', runtime: TestRuntime, artifacts: string, tag: string) {
  if (deviceProfile(device).capabilities.card === 'path-fs') await loadTone(runtime);
  await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
  const fx1 = await shot(runtime.session, artifacts, `${tag}-fx1`);
  await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
  const pages = [fx1, ...(await stockPages(runtime, artifacts, tag))];
  await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
  const file = path.join(artifacts, `${tag}.wav`);
  const { trigger } = await pausedTrigger(runtime.session);
  await captureNote(runtime.session, { file, trigger, tag: `${tag} stock sound` });
  return { pages, file };
}

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} digikit with no content module`, () => {
    const rig = runtimeRig(device, 'stock parity', {
      image: { kind: 'listed', roots: rootsOf('rt-dynfx'), symbols: ['DKRT_MEM'] },
      dsp: 'sharc', // compares PCM
      cards: {
        presets: { empty: { selection: [] } },
        inventory: { modules: [], kind: 'stock-parity', pinImage: true },
        initialPreset: 'empty',
      },
      evidence: {
        caseEnd: async (runtime) => {
          const overlay = path.join(reusable.parts().artifacts, 'digikit.overlay.bin');
          await rpc(runtime.session, 'card.overlay', { path: overlay });
          rig.overlays.push(overlay);
          await expectNoGuardHits(runtime.session);
          await runtime.session.expectNoFault('stock parity');
        },
      },
      // the sample transfer writes the +Drive, which is the firmware's own write: no card-write policy
      safety: {
        policy: 'default',
        onClose: (report) => {
          expect(report.write_events, 'write-watch on cf.expansion: no stray write').toBe(0);
          expect(report.flush_hits, 'flush check: no hit').toBe(0);
        },
      },
    });
    const reusable = rig.reusable();

    test('draws the stock FX pages and plays a stock sound as the untouched firmware does', async () => {
      const ours = reusable.fixture.runtime;
      const { artifacts } = reusable.parts();
      await drainInputs(ours.session);
      expect((await ours.dk.modules()).map((module) => module.name), 'no content module').toEqual([]);
      const our = await stockSound(device, ours, artifacts, 'digikit');

      const emulator = await startEmulator(device, {
        firmware: FIRMWARE[device],
        binary: daemonBinary(device),
        autoNo: true,
        dsp: 'sharc',
        cardImage: async () => reusable.baseline('empty').cardImage,
        scope: 'stock parity: untouched firmware',
      });
      const dk = emulatorDk(emulator.session);
      try {
        await emulator.session.client.call('run.mode', { mode: 'free' });
        const untouched = withWaitApi({ session: emulator.session, dk, close: async () => {} });
        await drainInputs(emulator.session);
        const stock = await stockSound(device, untouched, artifacts, 'stock');

        expect(new Set(stock.pages).size, 'FX1, DEL, REV and CHO are four pages').toBe(4);
        expect(our.pages, 'FX1, DEL, REV and CHO pixels').toEqual(stock.pages);
        const [a, b] = [readPcm(stock.file), readPcm(our.file)];
        const { differ, shift } = alignedCompare(a, b);
        record(artifacts, 'stock-parity', { samples: [a.length, b.length], peak: [peak(a), peak(b)], differ, shift });
        expect(peak(a), 'the stock sound is audible').toBeGreaterThan(0.01);
        expect(differ, 'samples that differ from the onsets on').toBe(0);
      } finally {
        dk.cancelPending();
        await emulator.close();
      }
    });
  });
}
