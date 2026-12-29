import { expect, test } from 'vitest';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { knobIndex, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { closeToMain, moveCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { stepLocks } from '@digi/regression/runtime/pattern-locks.ts';
import { stackChanged } from '@digi/regression/runtime/ui.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

// A knob written by name from another module (test/param-user, dk_param_set, dk_param_turn and dk_param_receive). Only what the firmware shows: its page, the step locks of its pattern and the MIDI it sends. Not run here: save
// and load (the word lies in the sound; run once on each device, finding 238 sections 6.1 and 7.2) and the switches of each call, which are host tests.

const MODULES = ['digikit/debug', 'test/sine', 'test/param-user'];
/** The values of test/param-user. */
const SET = 0x2000;
const TURNED = 0x3000;
const RECEIVED = 0x4000;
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

    /** Open the page of test/param-user and press `key` (with `held`: while that key is held), which writes, closes the page and leaves the machine page in front. Answers the
     * frames of the two pages before the write. */
    const write = async (rt: TestRuntime, key: 'YES' | 'UP' | 'RIGHT', held?: 'FUNC') => {
      const machinePage = await frame(rt);
      const depth = (await rt.ui.stack()).length;
      await rt.ui.tap('DOWN', { held: 'TRK', until: { stack: (now) => now.length === depth + 1, what: 'the page opens' } });
      const fixturePage = await newFrame(rt, [machinePage], 'the page of the fixture is drawn');
      await rt.ui.tap(key, { held, until: { stack: (now) => now.length === depth, what: 'the page writes and closes' } });
      return [machinePage, fixturePage];
    };

    /** RECORD held, PLAY. */
    const liveRecord = async (rt: TestRuntime) => {
      const rec = rt.session.key('RECORD');
      await rt.session.client.inputButton(rec, true);
      await panelKeys(rt).tap('PLAY');
      await rt.session.client.inputButton(rec, false);
    };

    test('a set is drawn by the machine page, also a set while FUNC is held', async () => {
      const rt = await run.load('param-set', spec);
      const artifacts = liveArtifacts(rt.session, 'param-set');
      await selectDynamicMachine(rt, artifacts);
      // the page with the value set, as the first write leaves it
      const seen = await write(rt, 'YES');
      await pollUntil(rt.clock, () => word(rt), (w) => w === SET, { withinMs: 4000, message: () => 'the set lands in the sound' });
      const drawn = await newFrame(rt, seen, 'the machine page draws the set value');
      record(artifacts, 'after-set', await rt.session.client.framebufferGet({ hash: true, data: true }));
      // the write is done when its page has closed: the refused turn leaves the value
      await write(rt, 'UP', 'FUNC');
      expect(await word(rt), 'a turn while FUNC is held writes nothing').toBe(SET);
      // another value, then the same set again with FUNC held: the page must come back to exactly that picture
      await write(rt, 'UP');
      await pollUntil(rt.clock, () => word(rt), (w) => w === TURNED, { withinMs: 4000, message: () => 'the turn lands in the sound' });
      await write(rt, 'YES', 'FUNC');
      await pollUntil(rt.clock, () => word(rt), (w) => w === SET, { withinMs: 4000, message: () => 'the set with FUNC held lands in the sound' });
      await pollUntil(rt.clock, () => frame(rt), (now) => now === drawn, { withinMs: 4000, message: () => 'the machine page draws the set value again' });
    });

    test('a turn by name in live recording locks the step and changes the value of the track', async () => {
      const rt = await run.load('param-turn', spec);
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'param-turn'));
      const locks = () => stepLocks(rt, device, 0, knobIndex(device, knob()));
      expect(await locks(), 'no step has a lock before').toEqual([]);
      await liveRecord(rt);
      await write(rt, 'UP');
      await pollUntil(rt.clock, () => word(rt), (w) => w === TURNED, { withinMs: 4000, message: () => 'the turn lands in the sound' });
      expect((await locks()).map((lock) => lock.value), 'the step of the turn holds the value').toEqual([TURNED]);
    });

    /** SETTINGS > MIDI CONFIG (row 3) > PORT CONFIG (row 1) > ENCODER DEST (row 7) to INT+EXT: without it the firmware sends no knob turn over MIDI. */
    const sendTurns = async (rt: TestRuntime) => {
      await closeToMain(rt);
      await rt.ui.tap('SETTINGS', { until: { stack: stackChanged, what: 'SETTINGS opens' } });
      for (const row of [3, 1]) {
        await moveCursor(rt, row);
        await rt.ui.tap('YES', { until: { stack: stackChanged, what: 'the next page opens' } });
      }
      await moveCursor(rt, 7);
      const before = await frame(rt);
      await rt.ui.tap('RIGHT', { until: { state: () => frame(rt), done: (now: string) => now !== before, what: 'the setting changes' } });
      await closeToMain(rt);
    };

    test('a received value in live recording locks the step, changes the value of the track and is not sent over MIDI', async () => {
      const rt = await run.load('param-receive', spec);
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'param-receive'));
      await sendTurns(rt);
      const locks = () => stepLocks(rt, device, 0, knobIndex(device, knob()));
      const sent = async () => {
        const din = await rpc<{ hex: string }>(rt.session, 'midi.out');
        const usb = await rpc<{ hex: string }>(rt.session, 'midi.usb.out');
        return { din: din.hex, usb: usb.hex };
      };
      expect(await locks(), 'no step has a lock before').toEqual([]);
      await liveRecord(rt);
      await sent();
      await write(rt, 'RIGHT');
      await pollUntil(rt.clock, () => word(rt), (w) => w === RECEIVED, { withinMs: 4000, message: () => 'the received value lands in the sound' });
      expect((await locks()).map((lock) => lock.value), 'the step of the received value holds it').toEqual([RECEIVED]);
      // MIDI leaves in order: once the CC of a later turn is out, a CC of the received value would be out too
      await write(rt, 'UP');
      const out = { din: '', usb: '' };
      await pollUntil(
        rt.clock,
        async () => {
          const now = await sent();
          out.din += now.din;
          out.usb += now.usb;
          return out;
        },
        (o) => o.din.length > 0 && o.usb.length > 0,
        { withinMs: 4000, message: () => 'the turn is sent over MIDI' },
      );
      // one control change on each port, with the value of the turn
      const turn = new RegExp(`^b[0-9a-f]{3}${(TURNED >> 8).toString(16)}$`);
      expect(out.din, 'DIN carries the turn alone').toMatch(turn);
      expect(out.usb, 'USB carries the turn alone').toMatch(turn);
    });
  },
);
