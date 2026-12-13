import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/runtime/rig/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/project-kit.ts';
import { initTrackSounds } from '@digi/regression/runtime/sound-init.ts';
import { playNote } from './play-note.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { landOnPage, storedKnobWord, viewChanged, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { emulatorClock, encoder, waitClock } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';

// A click on SHOT's SMP encoder (B on the Syntakt) opens the sample pool list, as on the Digitakt II and Digitone II (shot-picker.device.test.ts). The click is the machines
// service's: the peer-audio file takes the key hook of SourcePageView and the turn hook of its handler, and the click detector (services/machines/src/slots) ends the flow on a
// turn, a mode key or a release. Only the firmware shows that the hooks reach the page: which view is on top comes from the view observer (VIEW_CHANGED), never from a screen hash,
// and SMP is the sound object's stored word. The pool is empty on this card: the list opens with 16 unused slots, and a pick fills slot 1 from a file of the store, and the next trig plays it (the pitch of the captured note is the file's 440 Hz).

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const STOCK_TRACK = 1;
const tap = { holdMs: 40, until: { drained: true } } as const;

describeOn('st', 'SHOT SMP click on the Syntakt', () => {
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
  const handle = runtimeRig(device, 'SHOT SMP click', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: { async cardImage() {
      // The store holds one file and no pool entry names it: the pool is empty.
      const made = await storeSampleCard(device, { prefix: 'smp-click', name: 'click-fixture', shotPack, debugPack });
      dir = made.dir;
      return made.card;
    } },
  }).fresh();

  test('a click on SMP opens the pool list; NO, a turn and a stock page do not', async () => {
    const rt = handle.runtime;
    const { dk, session, ui } = rt;
    await expectRuntimeBoot(rt);
    const events: RuntimeEvents = await rt.listen({ fromBoot: true });
    const assigned = await events.until(
      'MACHINE_TYPE_ASSIGNED',
      (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'),
      { withinMs: 1000 },
    );
    const shotType = assigned.args[1]!;
    expect(shotType, 'the run-time range of the device').toBeGreaterThanOrEqual(dynamicRange(device)[0]);
    const setup = trackSetup(dk, events, {
      ready: { clock: rt.clock, withinMs: 30_000 },
      runTime: { first: dynamicRange(device)[0], modules: () => dk.modules() },
    });
    // The peer audio path starts with the first transport run: the pick's pool load needs it.
    await ui.tap('TRIG 1', tap);
    await ui.tap('PLAY', tap);
    await ui.tap('STOP', tap);
    // A known starting sound: the factory sounds carry LFOs on machine knobs that would move SMP by themselves.
    await withViewObserver(dk, events, async (base, generation) => {
      await initTrackSounds(rt, device, viewWatch(dk, generation), base, [SHOT_TRACK]);
    });
    await setup.setMachine(SHOT_TRACK - 1, shotType);
    const smpPosition = profile.modules!.knobs!.param_slots![0]!;
    const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
    expect(await smpOf(), 'SHOT starts with its default SMP').toBe(0);
    // The SMP encoder: the knob position is the SYN knob number, A is position 0.
    const smpPush = `PUSH ${'ABCDEFGH'[smpPosition]}`;
    const smpEnc = `ENC ${'ABCDEFGH'[smpPosition]}`;

    await withViewObserver(dk, events, async (base, generation) => {
      const watch: ViewWatch = viewWatch(dk, generation);
      const top = async () => (await watch.current()).object;
      const quiet = () => waitClock(emulatorClock(session), 600);
      const opened = viewChanged(watch, (c) => c.oldView === base.object);
      const closed = viewChanged(watch, (c) => c.view === base.object);

      // SHOT's own SRC page, with the encoder click: the pool list opens above the main screen.
      await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await ui.tap(smpPush, { holdMs: 40, until: opened });
      expect(await top(), 'the click opened a view above the main screen').not.toBe(base.object);
      await ui.tap('NO', { holdMs: 40, until: closed });
      expect(await top(), 'NO closed the list').toBe(base.object);
      expect(await smpOf(), 'closing changed nothing').toBe(0);

      // Press, turn, release is the stock coarse step: the turn ends the click, so no list opens.
      const key = session.key(smpPush);
      await session.client.inputButton(key, true);
      await quiet();
      await session.client.inputTurn(encoder(smpEnc), 1);
      await quiet();
      await session.client.inputButton(key, false);
      await quiet();
      expect(await top(), 'press, turn, release opened no list').toBe(base.object);

      // A stock machine's SRC page is untouched by the hooks: the same click opens nothing.
      await ui.tap(`TRIG ${STOCK_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await ui.tap(smpPush, tap);
      await quiet();
      expect(await top(), 'the click on a stock SRC page opened no list').toBe(base.object);

      // A pick: the list, slot 1 (the cursor to the top, one down), the file browser of the store, the file. SMP follows the slot.
      await ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await ui.tap(smpPush, { holdMs: 40, until: opened });
      for (let i = 0; i < 20; i++) await ui.tap('UP', tap);
      await ui.tap('DOWN', tap);
      await ui.tap('YES', tap); // the browser, at the root of samples/ ("..", then the file)
      await quiet();
      for (let i = 0; i < 4; i++) await ui.tap('UP', tap);
      await ui.tap('DOWN', tap);
      await ui.tap('YES', tap);
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 8000, message: 'SMP follows the picked slot (finding 178: dk_param_set on st)' });
      expect(await top(), 'the picker closed to the page').toBe(base.object);
      // The picked file reaches the peer's pool and the next trig plays it.
      const load = await events.until('POOL_LOAD', undefined, { withinMs: 20_000 });
      expect(load.args[1]! | 0, 'the peer acknowledged the picked sample').toBe(0);
      const note = await playNote(rt, 'smp-click-pick', SHOT_TRACK);
      expect(note.peakDb, `the trig after the pick is audible (${note.peakDb.toFixed(1)} dBFS)`).toBeGreaterThan(-40);
      expect(Math.abs(1200 * Math.log2(note.hz / 440)), `the trig after the pick plays the picked tone (${note.hz.toFixed(1)} Hz)`).toBeLessThan(100);
    });
    for (const m of await dk.modules()) expect(m.faults, `${m.name} faults`).toBe(0);
    await session.expectNoFault('SMP click on the Syntakt');
  });
});
