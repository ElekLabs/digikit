import { expect, test } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { lockedSteps, startRecording } from '@digi/regression/runtime/flows/step-locks.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { loadProject, ProjectLog, savePanelProject, type ProtocolRun } from '@digi/regression/runtime/project-kit.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

// A knob written by name from another module (test/param-user, dk_param_set and dk_param_turn).

const MODULES = {
  set: ['digikit/debug', 'test/sine', 'test/param-user'],
};
/** The values of test/param-user. */
const SET = 0x2000;
const TURNED = 0x3000;
const STABLE_BLOCKS = 300;

cardRigs(
  'a parameter set by name',
  { dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    const device = run.device as 'dt2' | 'dn2';
    // the project service, whose events end the save and the load: no module here needs it
    const spec = (modules: string[]) => ({
      modules: [...modules, 'core/services/project'],
      selection: modules.map((id) => run.mod(id).name),
      stableBlocks: STABLE_BLOCKS,
    });
    /** The first knob of the machine on track 1, as the sound stores it. */
    const word = (rt: TestRuntime) => storedKnobWord(rt, device, 1, deviceProfile(device).adapter!.machine!.param_slots![0]!);

    /** Open the page of test/param-user and press `key`, which writes, closes the page and leaves the machine page in front. */
    const write = async (rt: TestRuntime, key: 'YES' | 'UP') => {
      const depth = (await rt.ui.stack()).length;
      await rt.ui.tap('DOWN', { held: 'TRK', until: { stack: (now) => now.length === depth + 1, what: 'the page opens' } });
      await rt.ui.tap(key, { until: { stack: (now) => now.length === depth, what: 'the page writes and closes' } });
    };

    test('a set is drawn by the page, is saved with the project and comes back at a load; a turn writes the word too', async () => {
      const rt = await run.load('param-set', spec(MODULES.set));
      const artifacts = liveArtifacts(rt.session, 'param-set');
      const usb: ProtocolRun = (f) => run.usb(rt, f);
      const log = await ProjectLog.openBoot(usb, rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      await selectDynamicMachine(rt, artifacts);
      const before = await rt.session.client.framebufferGet({ hash: true });

      await write(rt, 'YES');
      await pollUntil(rt.clock, () => word(rt), (w) => w === SET, { withinMs: 4000, message: () => 'the set lands in the sound' });
      const drawn = await rt.session.client.framebufferGet({ hash: true, data: true });
      record(artifacts, 'after-set', drawn);
      expect(drawn.sha256, 'the machine page draws the set value').not.toBe(before.sha256);

      await savePanelProject(rt, { events: log, from: 0 });
      await write(rt, 'UP');
      await pollUntil(rt.clock, () => word(rt), (w) => w === TURNED, { withinMs: 4000, message: () => 'the turn lands in the sound' });
      await loadProject(rt, 0, { events: log, from: 0, saved: [0], dirty: 'reload' });
      expect(await word(rt), 'the saved value comes back').toBe(SET);
    });

    test('a turn by name in live recording locks the step it lands on', async () => {
      const rt = await run.load('param-turn', spec(MODULES.set));
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'param-turn'));
      expect(await lockedSteps(rt), 'no step has a lock before').toEqual([]);
      await startRecording(rt);
      await write(rt, 'UP');
      await panelKeys(rt).tap('STOP');
      expect((await lockedSteps(rt)).length, 'the turn is recorded on a step').toBeGreaterThan(0);
    });
  },
);
