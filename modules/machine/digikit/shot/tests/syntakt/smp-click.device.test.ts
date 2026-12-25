import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { landOnPage, storedKnobWord, viewChanged, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { emulatorClock, encoder, pollUntil, scheduledTurns, waitClock } from '@digi/test-support';
import { ENCODER, enc, overlayAt } from './overlay-screen.ts';
import { onScreen } from './second-page-rig.ts';
import { afterAll, expect, test } from 'vitest';

// Two cases in one file (the same card, with an empty pool): the controls page drawn over the stock SYN page, and the click on SMP. Each case ends on the stock track's page, so
// its first wait on the SHOT track's overlay is not already true, and each case works alone and in either order.
//
// SHOT's controls page draws over the stock SYN page on the Syntakt as on the other devices: the machines service hooks the machine page's draw (the stock draw first, then the
// module's overlay), and only for the SRC page of a track whose machine has the page. Only the firmware shows that the hook reaches the page and that the page's bitmap, font and
// type reads are right, so the test reads the screen: the overlay is the slot glyph of the SMP cell (overlay-screen.ts). A stock
// machine's SYN page and the AMP page of the SHOT track draw none.
//
// A click on SHOT's SMP encoder (D on every device: the overlay page's binding) opens the sample pool list, as on the Digitakt II and Digitone II (shot-picker.device.test.ts). The click is the machines
// service's: the peer-audio file takes the key hook of SourcePageView and the turn hook of its handler, and the click detector (services/machines/src/controls/click_queue) ends the flow on a
// turn, a mode key or a release. Only the firmware shows that the hooks reach the page: which view is on top comes from the view observer (VIEW_CHANGED), never from a screen hash,
// and SMP is the sound object's stored word. The pool is empty on this card: the list opens with 16 unused slots, and a pick fills slot 1 from a file of the store.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const STOCK_TRACK = 1;
const tap = { holdMs: 40, until: { drained: true } } as const;

describeOn('st', 'SHOT overlay and SMP click on the Syntakt', () => {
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
  const handle = runtimeRig(device, 'SHOT overlay and SMP click', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    safety: { policy: 'off' },
    cards: { async cardImage() {
      // The store holds one file and no pool entry names it: the pool is empty.
      const made = await storeSampleCard(device, { prefix: 'smp-click', name: 'click-fixture', shotPack, debugPack });
      dir = made.dir;
      return made.card;
    } },
  }).fresh();

  /** Boots, gives SHOT to its track and runs `body` with the view observer, then checks that no module and no firmware faulted. */
  async function withShot(
    name: string,
    body: (ctx: { rt: typeof handle.runtime; base: Parameters<Parameters<typeof withViewObserver>[2]>[0]; watch: ViewWatch }) => Promise<void>,
  ) {
    const rt = handle.runtime;
    const { dk, session } = rt;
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
    await setup.setMachine(SHOT_TRACK - 1, shotType);
    await withViewObserver(dk, events, async (base, generation) => {
      await body({ rt, base, watch: viewWatch(dk, generation) });
    });
    for (const m of await dk.modules()) expect(m.faults, `${m.name} faults`).toBe(0);
    await session.expectNoFault(name);
  }

  const shown = (s: boolean[][]) => overlayAt(s) !== undefined;
  const hidden = (s: boolean[][]) => overlayAt(s) === undefined;

  test('the SYN page of a SHOT track shows the overlay; a stock track and the AMP page do not', async () => {
    await withShot('SHOT overlay on the Syntakt', async ({ rt, base, watch }) => {
      const { ui } = rt;
      // TRIG shows the SRC page, whose first page is the SYN page; the SYN key would page on a SHOT track
      await ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, shown, 'the overlay is drawn over the SYN page of the SHOT track'));
      // a stock track's SYN page draws none
      await ui.tap(`TRIG ${STOCK_TRACK}`, onScreen(rt, hidden, 'the stock SYN page has no overlay'));
      await ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, shown, 'the overlay is drawn again on the SHOT track'));
      // the AMP page shares the stock draw routine and must not take the overlay
      await landOnPage(rt, watch, 'AMP', base);
      await pollUntil(rt.clock, () => grid(rt.session), hidden, { withinMs: 10_000, intervalMs: 250, message: () => 'the AMP page has no overlay' });
      // back to the SYN page, then to the stock track: the next case must find no overlay on the screen
      await ui.tap('SYN', onScreen(rt, shown, 'SYN goes back from AMP to the overlay page'));
      await ui.tap(`TRIG ${STOCK_TRACK}`, onScreen(rt, hidden, 'the case ends on the stock track, without the overlay'));
    });
  });

  test('a click on SMP opens the pool list; NO, a turn and a stock page do not', async () => {
    await withShot('SMP click on the Syntakt', async ({ rt, base, watch }) => {
      const { session, ui } = rt;
      const smpPosition = profile.modules!.knobs!.param_slots![0]!;
      const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
      expect(await smpOf(), 'SHOT starts with its default SMP').toBe(0);
      // The SMP encoder is the one the overlay page binds; smpPosition is only where the word is stored.
      const smpPush = `PUSH ${'ABCDEFGH'[ENCODER.smp]}`;
      const smpEnc = enc(ENCODER.smp);

      const top = async () => (await watch.current()).object;
      const quiet = () => waitClock(emulatorClock(session), 600);
      const opened = viewChanged(watch, (c) => c.oldView === base.object);
      const closed = viewChanged(watch, (c) => c.view === base.object);

      // SHOT's own SRC page, with the encoder click: the pool list opens above the main screen.
      // TRIG shows the SRC page, whose first page is the SYN page with SHOT's overlay; the SYN key would page on a SHOT track
      await ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, shown, 'TRIG shows the SRC page of SHOT, whose first page is the overlay page'));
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
      // TRIG shows the SRC page, whose first page is the SYN page with SHOT's overlay; the SYN key would page on a SHOT track
      await ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, shown, 'TRIG shows the SRC page of SHOT, whose first page is the overlay page'));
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

      // YES on a filled slot selects it: a turn moves SMP off slot 1 (the stock filter swallows the first counts, finding 201: turn until it moves, then read it back),
      // the click opens the list on that slot, the cursor goes to slot 1 and YES selects it. Nothing loads; SMP is slot 1 again and the page is back.
      const moved = (await scheduledTurns(session, rt.clock).turnUntilMoved(smpEnc, smpOf)).value;
      expect(moved, 'the turn moved SMP off slot 1').not.toBe(1);
      await ui.tap(smpPush, { holdMs: 40, until: opened });
      for (let i = 0; i < Math.abs(moved - 1); i++) await ui.tap(moved > 1 ? 'UP' : 'DOWN', tap);
      await ui.tap('YES', { holdMs: 40, until: closed });
      await pollEmulated(session, smpOf, (n) => n === 1, { emulatedMs: 4000, message: 'YES on the filled slot 1 selects it' });
      expect(await top(), 'selecting closed the whole flow to the page').toBe(base.object);
      await ui.tap(`TRIG ${STOCK_TRACK}`, onScreen(rt, hidden, 'the case ends on the stock track, without the overlay'));
    });
  });
});
