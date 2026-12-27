import { expect, test } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { loadProject, ProjectLog, savePanelProject, type ProtocolRun } from '@digi/regression/runtime/project-kit.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { encoder } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { seedStockPool, selectDynamicMachine, wav } from '../../../../modules/machine/digikit/shot/tests/shot-support.ts';

// A knob written by name from another module (test/param-user, dk_param_set and dk_param_turn), and SHOT's own pick, which writes as a turn does.

const MODULES = {
  set: ['digikit/debug', 'test/sine', 'test/param-user'],
  shot: ['digikit/debug', 'digikit/shot', 'test/track-select', 'test/stock-pool'],
};
/** The values of test/param-user. */
const SET = 0x2000;
const TURNED = 0x3000;
const STABLE_BLOCKS = 300;

cardRigs(
  'a parameter set by name',
  { dsp: 'link', roots: rootsOf('rt-dynfx'), symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    const device = run.device as 'dt2' | 'dn2';
    const spec = (modules: string[]) => ({ modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: STABLE_BLOCKS });
    /** The first knob of the machine on track 1, as the sound stores it. */
    const word = (rt: TestRuntime) => storedKnobWord(rt, device, 1, deviceProfile(device).adapter!.machine!.param_slots![0]!);

    /** Open the page of test/param-user and press `key`, which writes, closes the page and leaves the machine page in front. */
    const write = async (rt: TestRuntime, key: 'YES' | 'UP') => {
      const depth = (await rt.ui.stack()).length;
      await rt.ui.tap('DOWN', { held: 'TRK', until: { stack: (now) => now.length === depth + 1, what: 'the page opens' } });
      await rt.ui.tap(key, { until: { stack: (now) => now.length === depth, what: 'the page writes and closes' } });
    };

    /** Live recording on: REC held, PLAY. */
    const startRecording = async (rt: TestRuntime) => {
      const rec = rt.session.key('REC');
      await rt.session.client.inputButton(rec, true);
      await panelKeys(rt).tap('PLAY');
      await rt.session.client.inputButton(rec, false);
    };

    /** The steps that show another machine page while their TRIG is held than the page shows: the steps with a lock. */
    const lockedSteps = async (rt: TestRuntime) => {
      const frame = async () => (await rt.session.client.framebufferGet({ hash: true })).sha256;
      const plain = await frame();
      const locked: number[] = [];
      for (let step = 1; step <= 16; step++) {
        const key = rt.session.key(`TRIG ${step}`);
        await rt.session.client.inputButton(key, true);
        await panelKeys(rt).settle(200);
        if ((await frame()) !== plain) locked.push(step);
        await rt.session.client.inputButton(key, false);
        await panelKeys(rt).settle(200);
      }
      return locked;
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
      await pollEmulated(rt.session, () => word(rt), (w) => w === SET, { emulatedMs: 4000, message: 'the set lands in the sound' });
      const drawn = await rt.session.client.framebufferGet({ hash: true, data: true });
      record(artifacts, 'after-set', drawn);
      expect(drawn.sha256, 'the machine page draws the set value').not.toBe(before.sha256);

      await savePanelProject(rt, { events: log, from: 0 });
      await write(rt, 'UP');
      await pollEmulated(rt.session, () => word(rt), (w) => w === TURNED, { emulatedMs: 4000, message: 'the turn lands in the sound' });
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

    test("SHOT's pick in live recording locks the step", async () => {
      const rt = await run.load('param-shot', spec(MODULES.shot));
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
