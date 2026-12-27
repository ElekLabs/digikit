import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { fxProfile } from '@digi/regression/runtime/device-data.ts';
import { pageKit } from '@digi/regression/runtime/fx-pages-ui.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { loadProject, ProjectLog, savePanelProject, type ProtocolRun } from '@digi/regression/runtime/project-kit.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';

// An effect knob written by name from another module (test/param-user) while no effect page is open: the value is the kit's, and the project keeps it.

const MODULES = ['digikit/debug', 'test/dyn-fx-gain', 'test/param-user'];
/** The values of test/param-user. */
const SET = 0x2000;
const TURNED = 0x3000;
const STABLE_BLOCKS = 300;

cardRigs(
  'an effect knob set by name',
  { dsp: 'link', roots: rootsOf('rt-dynfx'), symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    test('a set and a turn land in the kit, and the set value is saved and comes back at a load', async () => {
      const rt = await run.load('param-fx', { modules: MODULES, selection: MODULES.map((id) => run.mod(id).name), stableBlocks: STABLE_BLOCKS });
      const usb: ProtocolRun = (f) => run.usb(rt, f);
      const log = await ProjectLog.openBoot(usb, rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      const kit = () => pageKit(rt, fxProfile(run.device)).raw(0);
      /** Open the page of test/param-user and press `key`, which writes and closes the page. */
      const write = async (key: 'DOWN' | 'LEFT') => {
        const depth = (await rt.ui.stack()).length;
        await rt.ui.tap('DOWN', { held: 'TRK', until: { stack: (now) => now.length === depth + 1, what: 'the page opens' } });
        await rt.ui.tap(key, { until: { stack: (now) => now.length === depth, what: 'the page writes and closes' } });
      };

      await write('DOWN');
      await pollEmulated(rt.session, kit, (v) => v === SET, { emulatedMs: 4000, message: 'the set lands in the kit' });
      await savePanelProject(rt, { events: log, from: 0 });
      await write('LEFT');
      await pollEmulated(rt.session, kit, (v) => v === TURNED, { emulatedMs: 4000, message: 'the turn lands in the kit' });
      await loadProject(rt, 0, { events: log, from: 0, saved: [0], dirty: 'reload' });
      expect(await kit(), 'the saved value comes back').toBe(SET);
    });
  },
);
