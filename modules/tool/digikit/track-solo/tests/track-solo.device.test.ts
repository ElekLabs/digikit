import fs from 'node:fs';
import path from 'node:path';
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
import { AUDIBLE_RATIO, noteHz, soundsOver, toneLevel } from '@digi/regression/runtime/tone-level.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'capabilities.dsp', is: 'sharc' },
  dsp: 'sharc',
  modules: ['test/sine', 'core/services/machines', 'core/services/shortcuts', 'core/services/sequencer'],
  incidental: [
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host test/sine needs; the machines service is not exercised here',
    },
  ],
});

/**
 * What only the audio and the panel show: holding NO and pressing a track key solos that track (the other tracks play no trigs), pressing it again restores them, and unloading the module
 * restores them too. The pattern has trigs on track 1 (steps 1 and 9, note C) and track 2 (steps 5 and 13, note G), both played by `test/sine`, so each track is one tone and the level of its
 * tone is the level of the track (as `services/sequencer/tests/device/sequencer-audio.device.test.ts`). Three phases, each played from a stop with the keys pressed before it:
 * track 2 soloed, nothing soloed, track 2 soloed and the module unloaded. The solo policy (`solo.c`) is a host test of the module; the shortcut rules are unit tests of the service.
 */
const SINE = 'test/sine';
const SOLO = 'digikit/track-solo';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const NOTE_1 = 60;
const NOTE_2 = 67;
const BARS = 3;
const SKIP_FRAMES = 120_000; // 2.5 s: the tail of a sine note ends within 2 s of the start of a capture
const DRAINED = { drained: true } as const;

/** The devices the module is packed for (its `ports` line). */
const PORTS = [...fs.readFileSync(path.join(import.meta.dirname, '../module.toml'), 'utf8').match(/^ports = \[(.*)\]$/m)![1]!.matchAll(/"([a-z0-9]+)-[0-9.]+"/g)].map((m) => m[1]!);

cardRigs('track solo: a soloed track is the only one that sounds', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && hasDsp(d) && PORTS.includes(d)), dsp: 'sharc', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('NO + TRIG 2 solos track 2, the same keys restore track 1, and unloading the module restores it', async () => {
    const rt: TestRuntime = await h.load('track-solo', { modules: [SINE, SOLO], selection: [SINE, SOLO].map((id) => moduleStorePath(h.device, id)) });
    const loaded = await bootInfoLoaded(rt.session, h.plan, 2);
    expect(loaded.results.slice(0, 2), 'the machine and the solo module load').toEqual([0, 0]);

    await programTrack(rt, h.device, 1, [1, 9], NOTE_1);
    await programTrack(rt, h.device, 2, [5, 13], NOTE_2);

    // the runtime refuses an unload while the transport plays (E_RELOAD_PLAYING): each phase plays from a stop and stops again
    const play = async (tag: string) => {
      await rt.ui.tap('PLAY', { until: DRAINED });
      const file = path.join(rt.session.runDir, `${tag}.wav`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture', path: file });
      await playBars(rt, BARS, `${tag}: the transport did not play ${BARS} bars`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture_stop' });
      await rt.ui.tap('STOP', { until: DRAINED });
      await rt.ui.tap('STOP', { until: DRAINED });
      const pcm = readPcm(file);
      const to = pcm.length / 2;
      return { track1: toneLevel(pcm, noteHz(NOTE_1), SKIP_FRAMES, to), track2: toneLevel(pcm, noteHz(NOTE_2), SKIP_FRAMES, to) };
    };
    const soloTrack2 = () => rt.ui.tap('TRIG 2', { until: DRAINED, held: 'NO' });

    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    await soloTrack2();
    const soloed = await play('soloed');
    await soloTrack2();
    const restored = await play('restored');
    await soloTrack2();
    expect(await h.usb(rt, (dk) => dk.unloadAndWait(moduleStorePath(h.device, SOLO))), 'the module unloads while track 2 is soloed').toEqual({ result: 0, unloaded: true });
    const unloaded = await play('unloaded');
    record(h.artifacts, 'tone-levels', { soloed, restored, unloaded });
    await rt.session.expectNoFault('track solo');

    const report = JSON.stringify({ soloed, restored, unloaded });
    console.info(`tone-levels ${report}`);
    expect(soundsOver(soloed.track2, soloed.track1), `track 2 sounds at least ${AUDIBLE_RATIO} times over the silent track 1 while soloed; ${report}`).toBe(true);
    expect(soundsOver(restored.track1, soloed.track1), `track 1 sounds with nothing soloed at least ${AUDIBLE_RATIO} times over its level while soloed; ${report}`).toBe(true);
    expect(soloed.track1, `track 1 is silent while track 2 is soloed (under 2% of its level); ${report}`).toBeLessThan(restored.track1 * 0.02);
    expect(soloed.track2 / restored.track2, `track 2 keeps its level while soloed; ${report}`).toBeGreaterThan(0.8);
    expect(soloed.track2 / restored.track2, report).toBeLessThan(1.25);
    expect(unloaded.track1 / restored.track1, `track 1 is back after the module unloaded; ${report}`).toBeGreaterThan(0.8);
    expect(unloaded.track1 / restored.track1, report).toBeLessThan(1.25);
    expect(unloaded.track2 / restored.track2, `track 2 is unchanged after the unload; ${report}`).toBeGreaterThan(0.8);
  });
});
