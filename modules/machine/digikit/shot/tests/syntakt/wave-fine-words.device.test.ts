import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pokeHalfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { knobIndex, soundObjectAddress, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { ENCODER } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, device, enc, onScreen, overlay, pageTo, secondPageRig, sourceView } from './second-page-rig.ts';

// A fine word of START and END (a raw word whose low byte is not zero; a word is unit * 256) must come through what the firmware does with a stored word, because the zoomed wave page leaves
// such words in the sound object (the fine turn case of smp-turn.device.test.ts). The Syntakt's path proven here: a project save and load. Only the firmware shows what it does to a word.
// Open [O], not proven: a p-lock and an LFO on a fine START. A turn under a held step key writes the live word and records the p-lock (finding 202; the SMP turn case of smp-turn shows the
// live word on SMP), and the peer frame never showed another START than the base while the step played, so no lock was seen to play; the lock lane is the stock setter's (finding 200: 0x48 words a step) and has no reader here yet.
// The Syntakt's LFO: whether it can reach a custom machine's START is open (a destination of the stock page, not of SHOT).

const FINE_START = 0x3412;
const FINE_END = 0x5634;
const STEP = 4; // detents of one unit of the stock encoder

describeOn('st', 'SHOT fine START and END words on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT fine words');

  const poke = async (rt: Parameters<typeof storedKnobWord>[0], position: number, value: number) => {
    const at = (await soundObjectAddress(rt, device, SHOT_TRACK)) + 0x14 + 2 * knobIndex(device, position);
    await pokeHalfword(rt.session, at, value);
  };

  test('a project save and load give a fine START and END back', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 0);
      const stored = (position: number) => storedKnobWord(rt, device, SHOT_TRACK, position);
      await poke(rt, POSITION.start, FINE_START);
      await poke(rt, POSITION.end, FINE_END);
      const turns = scheduledTurns(rt.session, rt.clock);
      // the turn is the firmware's own setter, so the kit counts as changed and the save writes it; the step adds whole units to the word as it is
      const start = (await turns.turnUntilMoved(enc(ENCODER.start), () => stored(POSITION.start), STEP)).value;
      const end = (await turns.turnUntilMoved(enc(ENCODER.end), () => stored(POSITION.end), STEP)).value;
      expect([start & 0xff, end & 0xff], `the turns kept the low bytes (START ${start.toString(16)}, END ${end.toString(16)})`).toEqual([0x12, 0x34]);
      await savePanelProject(rt);
      await poke(rt, POSITION.start, 0x1000);
      await poke(rt, POSITION.end, 0x2000);
      await loadPanelProject(rt);
      const after = await pollEmulated(rt.session, async () => [await stored(POSITION.start), await stored(POSITION.end)], (w) => w[0] === start && w[1] === end, {
        emulatedMs: 4000,
        message: `the load gives START ${start.toString(16)} and END ${end.toString(16)} back`,
      });
      expect(after).toEqual([start, end]);
    });
  });
});
