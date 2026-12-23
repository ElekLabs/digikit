import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { seedSettingsCard } from '@digi/regression/runtime/settings-record.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { pollUntil, scheduledTurns } from '@digi/test-support';
import { area, found, glyphById, glyphSet, grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { ENCODER, enc } from './overlay-screen.ts';
import { afterAll, expect, test } from 'vitest';

// A turn of SHOT's SMP encoder steps the sample slot on the Syntakt as on the Digitakt II and Digitone II: SMP is latched (read at note-on) and its range is 0 .. 15, and the
// pool holds samples in slots 0 and 1. The Syntakt's stock turn handler maps the encoder to a parameter code and the firmware's setter stores the word: only the firmware
// shows that the turn reaches the sound object (finding 170), so the test turns the encoder, reads SMP as the sound object stores it, and checks that the overlay's slot cell (the slot icon and the number beside it) repaints (the service owns the turn and the draw of its rows; the overlay replaces the knob cells of TUNE, PLAY and SMP).

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const samplePath = 'turn-fixture';
const SLOT_AREA = { w: 22, h: 17 } as const; // the slot icon with a two-digit number (as in the shared smp-turn test)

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
    // cold: the slot cell shows the number once the peer has loaded the slot's sample; the link model stores no PCM, so the cell stays on its loading mark
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: { async cardImage() {
      const made = await storeSampleCard(device, { prefix: 'smp-turn', name: samplePath, shotPack, debugPack });
      dir = made.dir;
      // Pool slots 0 and 1 both name the store file.
      const hex = Buffer.from(samplePath).toString('hex');
      seedSettingsCard(made.card, device, [[`${shot}/pool.0`, hex], [`${shot}/pool.1`, hex]]);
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
    await setup.setMachine(SHOT_TRACK - 1, assigned.args[1]!);
    const smpPosition = profile.modules!.knobs!.param_slots![0]!;
    const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
    expect(await smpOf(), 'SHOT starts with its default SMP').toBe(0);
    const smpEnc = enc(ENCODER.smp); // the overlay's bindings decide the knob (D); smpPosition is only where the word is stored

    await withViewObserver(dk, events, async () => {
      // the overlay's slot cell: the slot icon with the slot number beside it (the same reading as the shared smp-turn test)
      const drawn = (screen: boolean[][]) => placeOf(screen, 'play/slot', true) !== undefined;
      // TRIG shows the SRC page, whose first page is the SYN page; the SYN key would page on a SHOT track
      await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { state: () => grid(session), done: drawn, what: 'the SRC page of SHOT shows the slot icon', withinMs: 10_000 } });
      const start = await grid(session);
      const slotAt = placeOf(start, 'play/slot', true)!;
      const slotArea = (screen: boolean[][]) => area(screen, slotAt.x, slotAt.y, SLOT_AREA.w, slotAt.h);
      const settled = (find: (screen: boolean[][]) => boolean, message: string) =>
        pollUntil(rt.clock, () => grid(session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });
      const slot0 = slotArea(start);
      const turns = scheduledTurns(session, rt.clock);
      // the stock filter (finding 201) swallows the first counts after rest and after each step: turn until a step comes through
      expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'a turn of +1 on SMP moves it to slot 1').toBe(1);
      const slot1 = slotArea(await settled((s) => slotArea(s) !== slot0, 'the slot cell repaints after a turn of +1'));
      expect((await turns.turnUntilMoved(smpEnc, smpOf, -4)).value, 'a turn of -1 on SMP moves it back to slot 0').toBe(0);
      await settled((s) => slotArea(s) === slot0, 'the slot cell shows slot 0 again');
      expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'slot 1 again').toBe(1);
      await settled((s) => slotArea(s) === slot1, 'the slot cell shows slot 1 again');
      // TUNE is on the page once: SHOT's pitch parameter is mapped onto the stock TUNE knob (position tune_slot), not shown beside it. The stock knob's word is the
      // pitch the peer folds into the note, and a turn of it moves the knob the page draws (device data decides the position, never the device name).
      const tuneGlyph = glyphById(glyphSet(), 'widget/tune');
      const tunePosition = profile.adapter!.peer_audio!.tune_slot;
      const tuneEnc = `ENC ${'ABCDEFGH'[tunePosition]}`;
      const tuneOf = async () => await storedKnobWord(rt, device, SHOT_TRACK, tunePosition);
      const places = (screen: boolean[][]) => new Set(found(screen, tuneGlyph).map((h) => `${h.x},${h.y}`)).size;
      expect(places(await grid(session)), 'one pitch knob on the page').toBe(1);
      const tune0 = await tuneOf();
      // TUNE has the stock encoder filter too (finding 201: from rest the first counts are swallowed): turn until it moves, and assert the direction, not a step
      const moved = await turns.turnUntilMoved(tuneEnc, tuneOf);
      expect(moved.value, 'a turn of +1 on the stock TUNE knob raises its word, which the peer folds into SHOT\'s pitch').toBeGreaterThan(tune0);
      await pollUntil(rt.clock, () => grid(session), (screen) => places(screen) === 1, {
        withinMs: 10_000,
        intervalMs: 250,
        message: () => 'one pitch knob on the page after the turn',
      });
      // a turn with a step key held is the stock page's: the service leaves it alone and stock's sound-parameter setter writes the live word and records the p-lock (finding 202;
      // with no sequencer running nothing restores the word). The step key is the selected track's own TRIG key: on the Syntakt the TRIG keys also select the track, so another
      // track's key would move the page off SHOT and prove nothing. The turn moves the word by the stock step of one slot, from where the free turns left it.
      const stepKey = session.key(`TRIG ${SHOT_TRACK}`);
      await session.client.inputButton(stepKey, true);
      expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'a turn under a step key moves the live slot by the stock step').toBe(2);
      await session.client.inputButton(stepKey, false);
      expect(await smpOf(), 'the release leaves the live slot where the held turn put it').toBe(2);
      // a trigger leaves the slot where the turns put it: the next turn, taken after the trigger, steps from where the turns left it (2), so it moves the slot to 3
      await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { state: smpOf, done: (n) => n === 2, what: 'the trigger leaves the stored slot where the turns put it' } });
      expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'a turn after the trigger steps from the slot the turns left').toBe(3);
    });
    await session.expectNoFault('SMP turn on the Syntakt');
  });
});
