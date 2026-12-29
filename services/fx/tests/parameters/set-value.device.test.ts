import { test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { fxProfile } from '@digi/regression/runtime/device-data.ts';
import { pageKit } from '@digi/regression/runtime/fx-pages-ui.ts';
import { pollUntil } from '@digi/test-support';

// An effect knob written by name from another module (test/param-user) while no effect page is open: the value is the kit's. Not run here: the project keeps it (run on DT2 only, finding 238 sections 7.2 and 7.3).

const MODULES = ['digikit/debug', 'test/dyn-fx-gain', 'test/param-user'];
/** The values of test/param-user. */
const SET = 0x2000;
const TURNED = 0x3000;
const STABLE_BLOCKS = 300;

cardRigs(
  'an effect knob set by name',
  { dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    test('a set and a turn land in the kit, a set also while FUNC is held', async () => {
      const rt = await run.load('param-fx', { modules: MODULES, selection: MODULES.map((id) => run.mod(id).name), stableBlocks: STABLE_BLOCKS });
      const kit = () => pageKit(rt, fxProfile(run.device)).raw(0);
      /** Open the page of test/param-user and press `key` (with `held`: while that key is held), which writes and closes the page. */
      const write = async (key: 'DOWN' | 'LEFT', held?: 'FUNC') => {
        const depth = (await rt.ui.stack()).length;
        await rt.ui.tap('DOWN', { held: 'TRK', until: { stack: (now) => now.length === depth + 1, what: 'the page opens' } });
        await rt.ui.tap(key, { held, until: { stack: (now) => now.length === depth, what: 'the page writes and closes' } });
      };

      await write('DOWN');
      await pollUntil(rt.clock, kit, (v) => v === SET, { withinMs: 4000, message: () => 'the set lands in the kit' });
      await write('LEFT');
      await pollUntil(rt.clock, kit, (v) => v === TURNED, { withinMs: 4000, message: () => 'the turn lands in the kit' });
      await write('DOWN', 'FUNC');
      await pollUntil(rt.clock, kit, (v) => v === SET, { withinMs: 4000, message: () => 'the set with FUNC held lands in the kit' });
    });
  },
);
