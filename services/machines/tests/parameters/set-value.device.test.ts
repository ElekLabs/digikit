import { expect, test } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { knobIndex, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { stepLocks } from '@digi/regression/runtime/pattern-locks.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

// A knob written by name from another module (test/param-user, dk_param_set and dk_param_turn). Only what the firmware shows: its page and the step locks of its pattern. Not run here: save
// and load (the word lies in the sound; run once on each device, finding 238 sections 6.1 and 7.2) and the switches of each call, which are host tests.

const MODULES = ['digikit/debug', 'test/sine', 'test/param-user'];
/** The values of test/param-user. */
const SET = 0x2000;
const TURNED = 0x3000;
const STABLE_BLOCKS = 300;

cardRigs(
  'a parameter set by name',
  { dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    const device = run.device as 'dt2' | 'dn2';
    const spec = { modules: MODULES, selection: MODULES.map((id) => run.mod(id).name), stableBlocks: STABLE_BLOCKS };
    /** The position of the first knob of the machine. */
    const knob = () => deviceProfile(device).adapter!.machine!.param_slots![0]!;
    /** That knob on track 1, as the sound stores it. */
    const word = (rt: TestRuntime) => storedKnobWord(rt, device, 1, knob());
    const frame = async (rt: TestRuntime) => (await rt.session.client.framebufferGet({ hash: true })).sha256;
    /** Wait for a frame that is none of `seen`. */
    const newFrame = (rt: TestRuntime, seen: unknown[], what: string) =>
      pollUntil(rt.clock, () => frame(rt), (now) => !seen.includes(now), { withinMs: 4000, message: () => what });

    /** Open the page of test/param-user and press `key`, which writes, closes the page and leaves the machine page in front. Answers the frames of the two pages before the write. */
    const write = async (rt: TestRuntime, key: 'YES' | 'UP') => {
      const machinePage = await frame(rt);
      const depth = (await rt.ui.stack()).length;
      await rt.ui.tap('DOWN', { held: 'TRK', until: { stack: (now) => now.length === depth + 1, what: 'the page opens' } });
      const fixturePage = await newFrame(rt, [machinePage], 'the page of the fixture is drawn');
      await rt.ui.tap(key, { until: { stack: (now) => now.length === depth, what: 'the page writes and closes' } });
      return [machinePage, fixturePage];
    };

    test('a set is drawn by the machine page', async () => {
      const rt = await run.load('param-set', spec);
      const artifacts = liveArtifacts(rt.session, 'param-set');
      await selectDynamicMachine(rt, artifacts);
      // the page with the value set, as the first write leaves it
      const seen = await write(rt, 'YES');
      await pollUntil(rt.clock, () => word(rt), (w) => w === SET, { withinMs: 4000, message: () => 'the set lands in the sound' });
      const drawn = await newFrame(rt, seen, 'the machine page draws the set value');
      record(artifacts, 'after-set', await rt.session.client.framebufferGet({ hash: true, data: true }));
      // another value, then the same set again: the page must come back to exactly that picture
      await write(rt, 'UP');
      await pollUntil(rt.clock, () => word(rt), (w) => w === TURNED, { withinMs: 4000, message: () => 'the turn lands in the sound' });
      await write(rt, 'YES');
      await pollUntil(rt.clock, () => frame(rt), (now) => now === drawn, { withinMs: 4000, message: () => 'the machine page draws the set value again' });
    });

    test('a turn by name in live recording locks the step and changes the value of the track', async () => {
      const rt = await run.load('param-turn', spec);
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'param-turn'));
      const locks = () => stepLocks(rt, device, 0, knobIndex(device, knob()));
      expect(await locks(), 'no step has a lock before').toEqual([]);
      // live recording: RECORD held, PLAY
      const rec = rt.session.key('RECORD');
      await rt.session.client.inputButton(rec, true);
      await panelKeys(rt).tap('PLAY');
      await rt.session.client.inputButton(rec, false);
      await write(rt, 'UP');
      await pollUntil(rt.clock, () => word(rt), (w) => w === TURNED, { withinMs: 4000, message: () => 'the turn lands in the sound' });
      expect((await locks()).map((lock) => lock.value), 'the step of the turn holds the value').toEqual([TURNED]);
    });
  },
);
