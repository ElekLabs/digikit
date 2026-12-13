import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/runtime/rig/runtime-rig.ts';
import { machineHash, seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { playNote } from './play-note.ts';
import { storeSampleCard, toneWav } from './store-sample-card.ts';
import { landOnPage, storedKnobWord, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { pollUntil, scheduledTurns } from '@digi/test-support';
import { found, glyphById, glyphSet, grid, settledGlyph } from '@digi/regression/runtime/glyph-screen.ts';
import { afterAll, expect, test } from 'vitest';

// A turn of SHOT's SMP encoder steps the sample slot on the Syntakt as on the Digitakt II and Digitone II: SMP is latched (read at note-on) and its range is 0 .. 15, and the
// pool holds samples in slots 0 and 1. The Syntakt's stock turn handler maps the encoder to a parameter code and the firmware's setter stores the word: only the firmware
// shows that the turn reaches the sound object (finding 170), so the test turns the encoder, reads SMP as the sound object stores it, checks that the knob cell draws our glyph with the slot as its frame (the service owns the turn and the draw of its rows), and that the next trig plays the sample of the new slot (the peer reads SMP at the note-on: the pitch of the captured note names the slot).

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const tap = { holdMs: 40, until: { drained: true } } as const;
const samplePath = 'turn-fixture';
const secondPath = 'turn-fixture-b';
// slot 0 holds the default store tone (440 Hz), slot 1 a tone a fifth above: the pitch of the next trig names the slot that played
const slotHz = [440, 660];
const cents = (hz: number, expected: number) => 1200 * Math.log2(hz / expected);

describeOn('st', 'SHOT SMP turn on the Syntakt', () => {
  const device = 'st' as const;
  const profile = deviceProfile(device);
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const shotPack = pack(shot);
  const debugPack = pack(debug);
  const handle = runtimeRig(device, 'SHOT SMP turn', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: { async cardImage() {
      const made = await storeSampleCard(device, { prefix: 'smp-turn', name: samplePath, shotPack, debugPack, more: [{ name: secondPath, wav: toneWav(4_800, slotHz[1]) }] });
      dir = made.dir;
      // Pool slot 0 names the first store file, slot 1 the second.
      const hex = (name: string) => Buffer.from(name).toString('hex');
      seedSettingsCard(made.card, device, [[`${shot}/pool.0`, hex(samplePath)], [`${shot}/pool.1`, hex(secondPath)]]);
      return made.card;
    } },
  }).fresh();

  test('a turn of SMP steps the slot and the next trigger carries it', async () => {
    const rt = handle.runtime;
    const { dk, session, ui } = rt;
    await expectRuntimeBoot(rt);
    const events: RuntimeEvents = await rt.listen({ fromBoot: true });
    const assigned = await events.until(
      'MACHINE_TYPE_ASSIGNED',
      (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'),
      { withinMs: 1000 },
    );
    const setup = trackSetup(dk, events, {
      ready: { clock: rt.clock, withinMs: 30_000 },
      runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
    });
    // The peer audio path starts with the first transport run; the samples service then publishes both pool entries to the peer.
    await ui.tap('TRIG 1', tap);
    await ui.tap('PLAY', tap);
    await ui.tap('STOP', tap);
    for (let entry = 0; entry < 2; entry++) {
      const load = await events.until('POOL_LOAD', undefined, { withinMs: 20_000 });
      expect(load.args[1]! | 0, `the peer acknowledged pool entry ${entry}`).toBe(0);
    }
    // A known starting sound: the factory sounds carry LFOs on machine knobs that would move SMP by themselves.
    await withViewObserver(dk, events, async (base, generation) => {
      await initTrackSounds(rt, device, viewWatch(dk, generation), base, [SHOT_TRACK]);
    });
    await setup.setMachine(SHOT_TRACK - 1, assigned.args[1]!);
    const smpPosition = profile.modules!.knobs!.param_slots![0]!;
    const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
    expect(await smpOf(), 'SHOT starts with its default SMP').toBe(0);
    const smpEnc = `ENC ${'ABCDEFGH'[smpPosition]}`;

    await withViewObserver(dk, events, async (base, generation) => {
      const watch: ViewWatch = viewWatch(dk, generation);
      await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      // our glyph is drawn in the SMP cell, not the stock Decay knob that the row's value class comes from: the frame is the slot number
      const glyph = glyphById(glyphSet(), 'play/sample');
      const start = await settledGlyph(rt, glyph, 'the page opened');
      expect(found(start, glyph).map((h) => h.frame), 'the glyph shows slot 0').toEqual([0]);
      const turns = scheduledTurns(session, rt.clock);
      await turns.burst(smpEnc, 1, 1);
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'a turn of +1 on SMP moves it to slot 1' });
      // the cell repaints after the turn: the glyph's frame is the slot number
      await pollUntil(rt.clock, () => grid(session), (screen) => found(screen, glyph).some((h) => h.frame === 1), {
        withinMs: 10_000,
        intervalMs: 250,
        message: () => 'the glyph of SMP shows frame 1 after a turn of +1',
      });
      await turns.burst(smpEnc, 1, -1);
      await pollEmulated(session, smpOf, (n) => n === 0, { emulatedMs: 4000, message: 'a turn of -1 on SMP moves it back to slot 0' });
      await turns.burst(smpEnc, 1, 1);
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'slot 1 again' });
      // the next trig plays slot 1, and a turn back plays slot 0 again
      const second = await playNote(rt, 'smp-turn-slot1', SHOT_TRACK);
      expect(Math.abs(cents(second.hz, slotHz[1]!)), `the trig after the turn plays slot 1 (${second.hz.toFixed(1)} Hz)`).toBeLessThan(100);
      expect(await smpOf(), 'the trigger leaves the stored slot at 1').toBe(1);
      await turns.burst(smpEnc, 1, -1);
      await pollEmulated(session, smpOf, (n) => n === 0, { emulatedMs: 4000, message: 'a turn of -1 on SMP moves it back to slot 0' });
      const first = await playNote(rt, 'smp-turn-slot0', SHOT_TRACK);
      expect(Math.abs(cents(first.hz, slotHz[0]!)), `the trig after the turn back plays slot 0 (${first.hz.toFixed(1)} Hz)`).toBeLessThan(100);
    });
    await session.expectNoFault('SMP turn on the Syntakt');
  });
});
