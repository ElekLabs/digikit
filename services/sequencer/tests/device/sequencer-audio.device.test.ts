import path from 'node:path';
import { hasDsp, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { liveRelayPool } from '@digi/regression/runtime/memory-cell.ts';
import { servicePath } from '@digi/regression/runtime/service-files.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { readPcm } from '@digi/regression/runtime/pcm-files.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { playBars, programTrack } from '@digi/regression/runtime/sequencer-song.ts';
import { AUDIBLE_RATIO, noteHz, soundsOver, toneLevel } from '@digi/regression/runtime/tone-level.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'capabilities.dsp', is: 'sharc' },
  dsp: 'sharc',
  modules: ['test/sequencer-skip', 'test/sine', 'core/services/machines', 'core/services/sequencer'],
  incidental: [
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host test/sine needs; the machines service is not exercised here',
    },
  ],
});

/**
 * What only the audio shows: a track skipped through the sequencer service is silent, the others sound, and the unload of the module that skipped it gives the track back
 * (docs/plans/site-relay.md, finding 194). The pattern has trigs on track 1 (steps 1 and 9, note C) and track 2 (steps 5 and 13, note G, seven semitones up), both played by `test/sine`, so
 * each track is one tone: the level of the tone of a track is the level of the track. The fixture `test/sequencer-skip` skips track 1 (index 0 of the builder) in `init`. Three phases, each played from a stop: without
 * the fixture, with it, without it again. The same boot also shows the relay site of the real firmware (the host cases of the installer, `relay_tests.rs`, run over a fake platform and do not): with the fixture loaded the stock `jsr` of the builder is a `jmp.l` into the relay pool and the entry's row word is non-zero; a reload of the service while stopped reuses the entry (the site bytes are the same) and fills the row again; the whole run ends with no fault through the real tail. Each phase's capture drops its first 2.5 s (the tails of the notes before the change) and reads the tone levels of the rest.
 */
const SINE = 'test/sine';
const SKIPPER = 'test/sequencer-skip';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const NOTE_1 = 60;
const NOTE_2 = 67;
const BARS = 3;
const SERVICE = 'sequencer';
const JMP_L = 0x4ef9; // `jmp.l ABS` opcode word
const DESC_ROW = 32; // the offset of the row word in a pool entry (the descriptor, runtime/core/src/rs/src/package/loader/relay/entry.rs)
const SKIP_FRAMES = 120_000; // 2.5 s: the tail of a sine note (0.67 s and its release) ends within 2 s of the start of a capture
const DRAINED = { drained: true } as const;

cardRigs('sequencer: a skipped track is silent', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && hasDsp(d)), dsp: 'sharc', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('track 1 is silent while the fixture is loaded, track 2 keeps sounding, and track 1 sounds again after the unload', async () => {
    const rt: TestRuntime = await h.load('sequencer-audio', { modules: [SINE, SKIPPER], selection: [SINE, SKIPPER].map((id) => moduleStorePath(h.device, id)) });
    const loaded = await bootInfoLoaded(rt.session, h.plan, 2);
    expect(loaded.results.slice(0, 2), 'the machine and the fixture load').toEqual([0, 0]);
    const skipper = moduleStorePath(h.device, SKIPPER);
    expect(await h.usb(rt, (dk) => dk.unloadAndWait(skipper)), 'the fixture is unloaded: both tracks start unskipped').toEqual({ result: 0, unloaded: true });

    await programTrack(rt, h.device, 1, [1, 9], NOTE_1);
    await programTrack(rt, h.device, 2, [5, 13], NOTE_2);

    // the runtime refuses a load or an unload while the transport plays (E_RELOAD_PLAYING): each phase plays from a stop and stops again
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
      return { track1: toneLevel(pcm, noteHz(NOTE_1), SKIP_FRAMES, to), track2: toneLevel(pcm, noteHz(NOTE_2), SKIP_FRAMES, to), frames: to };
    };

    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const before = await play('before');
    expect(await h.usb(rt, (dk) => dk.loadAndWait(skipper)), 'the fixture loads').toEqual({ result: 0, unloaded: false });
    const site = portAnchorAddress(h.device, FIRMWARE[h.device], SITE);
    const head = async () => [await word(rt.session, site), await word(rt.session, site + 4)];
    const [first, second] = await head();
    expect(first! >>> 16, 'the site starts with jmp.l').toBe(JMP_L);
    const target = ((first! & 0xffff) << 16 | second! >>> 16) >>> 0;
    const { base: relayBase, len: relayLen } = await liveRelayPool(rt.session, h.plan);
    expect(relayLen, 'the runtime claimed its relay pool').toBeGreaterThan(0);
    expect(target, 'the jmp.l target is inside the relay pool, not in the builder').toBeGreaterThanOrEqual(relayBase);
    expect(target).toBeLessThan(relayBase + relayLen);
    const row = () => word(rt.session, target + DESC_ROW);
    expect(await row(), 'the entry the site jumps to holds the service callback in its row').not.toBe(0);
    const skipped = await play('skipped');
    const patched = await head();
    expect(await h.usb(rt, (dk) => dk.reloadAndWait(servicePath(SERVICE))), 'stopped: the reload goes through').toEqual({ result: 0, unloaded: true });
    expect(await head(), 'the reload reuses the pool entry: the site is not patched again').toEqual(patched);
    expect(await row(), 'the reload filled the row of the same entry again').not.toBe(0);
    expect(await h.usb(rt, (dk) => dk.unloadAndWait(skipper))).toEqual({ result: 0, unloaded: true });
    const after = await play('after');
    record(h.artifacts, 'tone-levels', { before, skipped, after });
    await rt.session.expectNoFault('the skipped track');

    const report = JSON.stringify({ before, skipped, after });
    console.info(`tone-levels ${report}`);
    expect(soundsOver(skipped.track2, skipped.track1), `track 2 sounds at least ${AUDIBLE_RATIO} times over the silent track 1 with the fixture loaded; ${report}`).toBe(true);
    expect(soundsOver(before.track1, skipped.track1), `track 1 sounds before the fixture at least ${AUDIBLE_RATIO} times over its level with it; ${report}`).toBe(true);
    expect(skipped.track1, `track 1 is silent with the fixture loaded (under 2% of its level before); ${report}`).toBeLessThan(before.track1 * 0.02);
    expect(skipped.track2 / before.track2, `track 2 keeps its level with the fixture loaded; ${report}`).toBeGreaterThan(0.8);
    expect(skipped.track2 / before.track2, report).toBeLessThan(1.25);
    expect(after.track1 / before.track1, `track 1 is back after the unload; ${report}`).toBeGreaterThan(0.8);
    expect(after.track1 / before.track1, report).toBeLessThan(1.25);
    expect(after.track2 / before.track2, `track 2 is unchanged after the unload; ${report}`).toBeGreaterThan(0.8);
  });
});
