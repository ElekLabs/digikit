import path from 'node:path';
import { peak, windowRms } from '@digi/signal';
import { hasDsp } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { readPcm } from '@digi/regression/runtime/pcm-files.ts';
import { playBars, programTrack } from '@digi/regression/runtime/sequencer-song.ts';
import { encodeSettings } from '@digi/regression/runtime/project-kit.ts';
import type { TestRuntime } from '@digi/regression/test-runtime.ts';
import { schema } from '../workbench/gen/settings.ts';

/**
 * What only the firmware shows: a step mask the module publishes decides which programmed trigs of a track sound, and unloading the module gives them back. Track 1 has a trig on every
 * one of its 16 steps (note C, `test/sine`); the settings record on the card drives track 1 with gravity at density 1 before the first boot. A hit of `test/sine` rings for about 0.7 s and
 * its release, so one hit in a pass of 16 steps (2 s at the default tempo) leaves the rest of the pass quiet, and every trig that is not rested keeps it loud. The capture is read as
 * windows of 50 ms (`windowRms`): a window is loud, quiet or neither by its level against the capture's peak, and an onset is a loud window after a quiet one. Gravity's first place is
 * step 0, so the mask of density 1 has one hit a pass (`MASK_STEPS`; the host test of the generators pins the table): `MASK_STEPS.length` onsets for each pass played, a quiet window in every
 * pass, and after the unload no quiet window at all (all 16 trigs sound). The first mask is published in the first pass and takes effect in the second, so the capture starts after two passes.
 * The generators are host tests of the module and the mask logic is unit tests of the sequencer service; what only the audio shows is that a rested step makes no sound.
 */
const SINE = 'test/sine';
const MANTRA = 'digikit/mantra';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const NOTE = 60;
const STEPS = 16;
const PASSES = 4;
const DENSITY = 1;
const MASK_STEPS = [0];
const WINDOW_FRAMES = 2400;
const LOUD = 0.3;
const QUIET = 0.05;
const DRAINED = { drained: true } as const;
const SETTING = (id: string) => `${MANTRA}/${id}`;
const be32 = (n: number) => Buffer.from([n >>> 24, (n >>> 16) & 0xff, (n >>> 8) & 0xff, n & 0xff]);
/** The index of a choice of a setting, from the module's generated settings schema. */
const choiceIndex = (id: string, label: string): number => {
  const setting = schema.settings.find((s) => s.id === id);
  if (!setting || setting.kind !== 'choice') throw new Error(`${id} is no choice setting of ${MANTRA}`);
  const at = (setting.choices as readonly string[]).indexOf(label);
  if (at < 0) throw new Error(`${label} is no choice of ${id}`);
  return at;
};

/** How a capture (stereo, interleaved) sounds: its windows of `WINDOW_FRAMES` frames by level against the peak, the quiet ones and the onsets (a loud window after a quiet one). */
function shape(pcm: Float32Array): { quiet: number; onsets: number } {
  const mono = new Float32Array(pcm.length / 2);
  for (let n = 0; n < mono.length; n++) mono[n] = (pcm[2 * n]! + pcm[2 * n + 1]!) / 2;
  const top = peak(mono);
  let quiet = 0;
  let onsets = 0;
  let last: 'quiet' | 'loud' | undefined;
  for (const level of windowRms(mono, WINDOW_FRAMES)) {
    if (level < QUIET * top) {
      quiet++;
      last = 'quiet';
    } else if (level > LOUD * top) {
      if (last === 'quiet') onsets++;
      last = 'loud';
    }
  }
  return { quiet, onsets };
}

cardRigs('mantra: a published step mask decides which trigs sound', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && hasDsp(d)), dsp: 'sharc', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('gravity at density 1 sounds one step of a full track in each pass, and unloading the module restores all 16', async () => {
    const settings = encodeSettings(1, [
      [SETTING('track1'), be32(1)],
      [SETTING('gen1'), Buffer.from([choiceIndex('gen1', 'Gravity')])],
      [SETTING('dens1'), be32(DENSITY)],
    ]);
    const padded = Buffer.concat([settings, Buffer.alloc(512 * Math.ceil(settings.length / 512) - settings.length)]);
    const mantra = moduleStorePath(h.device, MANTRA);
    const rt: TestRuntime = await h.load('mantra', { modules: [SINE, MANTRA], selection: [SINE, MANTRA].map((id) => moduleStorePath(h.device, id)), foreign: { [h.store.setA]: padded } });
    const loaded = await bootInfoLoaded(rt.session, h.plan, 2);
    expect(loaded.results.slice(0, 2), 'the machine and mantra load').toEqual([0, 0]);

    await programTrack(rt, h.device, 1, Array.from({ length: STEPS }, (_, i) => i + 1), NOTE);

    // the runtime refuses an unload while the transport plays (E_RELOAD_PLAYING): each phase plays from a stop and stops again
    const play = async (tag: string) => {
      await rt.ui.tap('PLAY', { until: DRAINED });
      await playBars(rt, 2, `${tag}: the transport did not play two passes`);
      const file = path.join(rt.session.runDir, `${tag}.wav`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture', path: file });
      await playBars(rt, PASSES, `${tag}: the transport did not play ${PASSES} passes`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture_stop' });
      await rt.ui.tap('STOP', { until: DRAINED });
      await rt.ui.tap('STOP', { until: DRAINED });
      return shape(readPcm(file));
    };

    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const gated = await play('gated');
    expect(await h.usb(rt, (dk) => dk.unloadAndWait(mantra)), 'mantra unloads while the transport is stopped').toEqual({ result: 0, unloaded: true });
    const restored = await play('restored');
    record(h.artifacts, 'rested-steps', { gated, restored });
    await rt.session.expectNoFault('mantra');

    const report = JSON.stringify({ gated, restored, passes: PASSES, hitsEachPass: MASK_STEPS.length, steps: STEPS });
    console.info(`rested-steps ${report}`);
    // the capture starts and ends inside a pass (a poll of emulated time decides where): a pass more or less at either end
    const hits = MASK_STEPS.length * PASSES;
    expect(gated.onsets, `one onset for each hit of each pass played (${hits}, a pass more or less at the ends); ${report}`).toBeGreaterThanOrEqual(hits - MASK_STEPS.length);
    expect(gated.onsets, report).toBeLessThanOrEqual(hits + MASK_STEPS.length);
    expect(gated.quiet, `the rested steps are silent: a quiet stretch in each pass; ${report}`).toBeGreaterThanOrEqual(PASSES - 1);
    expect(restored.quiet, `after the unload every trig sounds: no quiet window; ${report}`).toBe(0);
  });
});
