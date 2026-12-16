import fs from 'node:fs';
import { trackSetup, withViewObserver, type RuntimeEvents } from '@digi/dk-session';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/project-kit.ts';
import { storeSampleCard } from '../store-sample-card.ts';
import { landOnPage, viewWatch, type ViewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { overlayAt } from './overlay-screen.ts';
import { pollUntil } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';

// SHOT's controls page draws over the stock SYN page on the Syntakt as on the other devices: the machines service hooks the machine page's draw (the stock draw first, then the
// module's overlay), and only for the SRC page of a track whose machine has the page. Only the firmware shows that the hook reaches the page and that the page's bitmap, font and
// type reads are right, so the test reads the screen: the overlay is the slot glyph of the SMP cell (overlay-screen.ts). A stock
// machine's SYN page and the AMP page of the SHOT track draw none.

const shot = 'digikit/shot';
const debug = 'digikit/debug';
const SHOT_TRACK = 3;
const STOCK_TRACK = 1;

describeOn('st', 'SHOT overlay on the Syntakt', () => {
  const device = 'st' as const;
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
    handle.runtime.session.keepDiagnostics();
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  const shotPack = pack(shot);
  const debugPack = pack(debug);
  const handle = runtimeRig(device, 'SHOT overlay', {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'cold',
    safety: { policy: 'off' },
    cards: { async cardImage() {
      const made = await storeSampleCard(device, { prefix: 'overlay', name: 'overlay-fixture', shotPack, debugPack });
      dir = made.dir;
      return made.card;
    } },
  }).fresh();

  test('the SYN page of a SHOT track shows the overlay; a stock track and the AMP page do not', async () => {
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

    await withViewObserver(dk, events, async (base, generation) => {
      const watch: ViewWatch = viewWatch(dk, generation);
      const settled = (find: (screen: boolean[][]) => boolean, message: string) =>
        pollUntil(rt.clock, () => grid(session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });

      const shown = (s: boolean[][]) => overlayAt(s) !== undefined;
      const hidden = (s: boolean[][]) => overlayAt(s) === undefined;
      const onScreen = (done: (s: boolean[][]) => boolean, what: string) => ({ until: { state: () => grid(session), done, what, withinMs: 10_000 } }) as const;

      // TRIG shows the SRC page, whose first page is the SYN page; the SYN key would page on a SHOT track
      await ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(shown, 'the overlay is drawn over the SYN page of the SHOT track'));
      // a stock track's SYN page draws none
      await ui.tap(`TRIG ${STOCK_TRACK}`, onScreen(hidden, 'the stock SYN page has no overlay'));
      await ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(shown, 'the overlay is drawn again on the SHOT track'));
      // the AMP page shares the stock draw routine and must not take the overlay
      await landOnPage(rt, watch, 'AMP', base);
      await settled(hidden, 'the AMP page has no overlay');
    });
    for (const m of await dk.modules()) expect(m.faults, `${m.name} faults`).toBe(0);
    await session.expectNoFault('SHOT overlay on the Syntakt');
  });
});
