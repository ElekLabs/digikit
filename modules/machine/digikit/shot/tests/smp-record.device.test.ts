import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { expect, test } from 'vitest';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { lockedSteps, startRecording } from '@digi/regression/runtime/flows/step-locks.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { encoder } from '@digi/test-support';
import { seedStockPool, wav } from './shot-support.ts';

// SHOT's own pick writes as a turn of SMP does (dk_param_turn): in live recording it locks a step.

const MODULES = ['digikit/debug', 'digikit/shot', 'test/track-select', 'test/stock-pool'];
const STABLE_BLOCKS = 300;

cardRigs(
  'a sample pick',
  { dsp: 'link', roots: rootsOf('rt-dynfx'), symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    const spec = { modules: MODULES, selection: MODULES.map((id) => run.mod(id).name), stableBlocks: STABLE_BLOCKS };

    test("SHOT's pick in live recording locks the step", async () => {
      const rt = await run.load('param-shot', spec);
      await seedStockPool(rt, 'KICKS', ['K1', 'K2'], wav(1, [440, 660]));
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'param-shot'));
      expect(await lockedSteps(rt), 'no step has a lock before').toEqual([]);
      await startRecording(rt);
      const depth = (await rt.ui.stack()).length;
      // the click on SMP opens the slot list; one encoder step down and YES picks the other sample
      await rt.ui.tap('PUSH D', { until: { stack: (now) => now.length === depth + 1, what: 'the click opens the slot list' } });
      await rt.session.client.inputTurn(encoder('ENC D'), 1);
      await panelKeys(rt).settle(200);
      await rt.ui.tap('YES', { until: { stack: (now) => now.length === depth, what: 'the pick closes the list' } });
      await panelKeys(rt).tap('STOP');
      expect((await lockedSteps(rt)).length, 'the pick is recorded on a step').toBeGreaterThan(0);
    });
  },
);
