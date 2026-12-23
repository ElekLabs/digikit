import fs from 'node:fs';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { emulatorClock } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { storeSampleCard } from '../store-sample-card.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "SHOT's peer voice plays a store sample on the real peer CPU image, chosen through the firmware's own machine commit on two tracks, and the stock TUNE knob folds into its pitch",
  devices: { where: 'capabilities.dsp', is: 'peer' },
  modules: ['digikit/shot', 'core/services/machines', 'core/services/samples', 'digikit/debug'],
  patchModules: ['core/peer-audio', 'core/health', 'core/input', 'core/card-guard', 'core/rows'],
  incidental: [{ module: 'digikit/debug', reason: 'reports module load status' }],
  plusdrive: true,
  dksampleWasm: true,
});

// How fast the Syntakt's peer takes a store sample into its pool. The samples service reads the card file and the platform's pump hands the chunks to the peer at its frame rate;
// only the firmware's peer shows how many chunks it accepts a second, so this is a device test. The sample is 80 s of mono at 48 kHz, generated here (3,840,000 frames), and the
// load must publish within the emulated-time budget: 128,000 frames a second.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const samplePath = 'load-rate-fixture';
const FRAMES = 3_840_000;
const RATE = 48_000;
const BUDGET_MS = 30_000;
const tap = { holdMs: 40, until: { drained: true } } as const;

/** A mono 16-bit WAV of `frames` frames of a tone at 48 kHz. */
function longWav(frames: number): Uint8Array {
  const pcm = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++) pcm.writeInt16LE(Math.round(12000 * Math.sin((2 * Math.PI * 440 * i) / RATE)), i * 2);
  const h = Buffer.alloc(44);
  h.write('RIFF', 0);
  h.writeUInt32LE(36 + pcm.length, 4);
  h.write('WAVEfmt ', 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * 2, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36);
  h.writeUInt32LE(pcm.length, 40);
  return Uint8Array.from(Buffer.concat([h, pcm]));
}

describeOn('st', 'a long store sample loads into the Syntakt peer at the peer frame rate', () => {
  const device = 'st' as const;
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const shotPack = pack(shot);
  const debugPack = pack(debug);
  const handle = runtimeRig(device, 'long store sample load', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    // cold: measures the peer program's intake rate of the sample load, which the link model does not have
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: { async cardImage() {
      const made = await storeSampleCard(device, { prefix: 'peer-load-rate', name: samplePath, shotPack, debugPack, wav: longWav(FRAMES) });
      dir = made.dir;
      seedSettingsCard(made.card, device, [[`${shot}/pool.0`, Buffer.from(samplePath).toString('hex')]]);
      return made.card;
    } },
  }).fresh();

  test('80 s of mono publishes within the emulated-time budget', async () => {
    const rt = handle.runtime;
    const { ui, session } = rt;
    await expectRuntimeBoot(rt);
    const events = await rt.listen({ fromBoot: true });
    // The peer audio path starts with the first transport run.
    await ui.tap('TRIG 1', tap);
    await ui.tap('PLAY', tap);
    await ui.tap('STOP', tap);
    const clock = emulatorClock(session);
    const start = await clock.now();
    const load = await events.until('POOL_LOAD', undefined, { withinMs: BUDGET_MS });
    const ms = (await clock.now()) - start;
    console.log(`LOAD ${FRAMES} frames in ${ms} ms emulated: ${Math.round((FRAMES * 1000) / ms)} frames/s`);
    expect(load.args[1]! | 0, 'the peer acknowledged the publication').toBe(0);
    expect(load.args[2], 'the sample was published in full').toBe(FRAMES);
  });
});
