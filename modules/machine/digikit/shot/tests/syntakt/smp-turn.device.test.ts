import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash, seedSettingsCard } from '@digi/regression/runtime/project-kit.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { pollUntil, scheduledTurns } from '@digi/test-support';
import { area, grid } from '@digi/regression/runtime/glyph-screen.ts';
import { BOX, ENCODER, enc, overlayAt } from './overlay-screen.ts';
import { afterAll, expect, test } from 'vitest';

// A turn of SHOT's SMP encoder steps the sample slot on the Syntakt as on the Digitakt II and Digitone II: SMP is latched (read at note-on) and its range is 0 .. 15, and the
// pool holds samples in slots 0 and 1. The Syntakt's stock turn handler maps the encoder to a parameter code and the firmware's setter stores the word: only the firmware
// shows that the turn reaches the sound object (finding 170), so the test turns the encoder, reads SMP as the sound object stores it, and checks that the slot box of the page's overlay repaints with the slot (the service owns the turn and the draw of its rows; the overlay replaces the knob cells of TUNE, PLAY and SMP).

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const tap = { holdMs: 40, until: { drained: true } } as const;
const samplePath = 'turn-fixture';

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
      await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await stableFrameHash(rt); // TRIG shows the SRC page, whose first page is the SYN page; the SYN key would page on a SHOT track
      // the overlay's slot box shows the slot: a turn repaints it
      const settled = (find: (screen: boolean[][]) => boolean, message: string) =>
        pollUntil(rt.clock, () => grid(session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });
      const start = await settled((s) => overlayAt(s) !== undefined, 'the overlay is drawn');
      const box = overlayAt(start)!;
      const slotBox = (screen: boolean[][]) => area(screen, box.x + BOX.slotDx, box.y, BOX.w, BOX.h);
      const slot0 = slotBox(start);
      const turns = scheduledTurns(session, rt.clock);
      await turns.burst(smpEnc, 1, 1);
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'a turn of +1 on SMP moves it to slot 1' });
      const slot1 = slotBox(await settled((s) => slotBox(s) !== slot0, 'the slot box repaints after a turn of +1'));
      await turns.burst(smpEnc, 1, -1);
      await pollEmulated(session, smpOf, (n) => n === 0, { emulatedMs: 4000, message: 'a turn of -1 on SMP moves it back to slot 0' });
      await settled((s) => slotBox(s) === slot0, 'the slot box shows slot 0 again');
      await turns.burst(smpEnc, 1, 1);
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'slot 1 again' });
      await settled((s) => slotBox(s) === slot1, 'the slot box shows slot 1 again');
      // a turn with a step key held is a p-lock the stock page records: the service leaves it to the page, so the base slot stays where it was. The step key is the selected
      // track's own TRIG key: on the Syntakt the TRIG keys also select the track, so another track's key would move the page off SHOT and prove nothing.
      const stepKey = session.key(`TRIG ${SHOT_TRACK}`);
      await session.client.inputButton(stepKey, true);
      await turns.burst(smpEnc, 1, 1);
      await session.client.inputButton(stepKey, false);
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 1500, message: 'the base slot stays 1 after a turn under a step key' });
      expect(await smpOf(), 'a p-lock turn leaves the base slot at 1').toBe(1);
      // TUNE: SHOT's pitch parameter is mapped onto the stock TUNE knob (position tune_slot). The stock knob's word is the pitch the peer folds into the note, and a turn of it
      // repaints the overlay's tune box (device data decides the position, never the device name).
      const tunePosition = profile.adapter!.peer_audio!.tune_slot!;
      const tuneEnc = `ENC ${'ABCDEFGH'[tunePosition]}`;
      const tuneOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, tunePosition)) >> 8;
      const tuneBox = (screen: boolean[][]) => area(screen, box.x, box.y, BOX.w, BOX.h);
      const tuned0 = tuneBox(await grid(session));
      const tune0 = await tuneOf();
      await turns.burst(tuneEnc, 1, 1);
      await pollEmulated(session, tuneOf, (n) => n === tune0 + 1, { emulatedMs: 4000, message: 'a turn of the stock TUNE knob moves its word, which the peer folds into SHOT\'s pitch' });
      await settled((s) => tuneBox(s) !== tuned0, 'the tune box repaints after a turn of TUNE');
      // a trigger leaves the slot where the turns put it
      await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      expect(await smpOf(), 'the trigger leaves the stored slot at 1').toBe(1);
    });
    await session.expectNoFault('SMP turn on the Syntakt');
  });
});
