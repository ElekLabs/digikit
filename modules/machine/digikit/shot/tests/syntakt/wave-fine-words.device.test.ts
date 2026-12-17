import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pokeHalfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { knobIndex, peerKnobWord, soundObjectAddress, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { ENCODER } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, device, enc, onScreen, overlay, pageTo, secondPageRig, sourceView } from './second-page-rig.ts';
import { tapMode } from '../wave-playhead.ts';

// A fine word of START and END (a raw word whose low byte is not zero; a word is unit * 256) must come through what the firmware does with a stored word, because the zoomed wave page leaves
// such words in the sound object (wave-fine-turn.device.test.ts). The Syntakt's paths: a project save and load, and the playback of a p-lock, whose word reaches the peer voice through MAIN's
// copy of the MAIN-to-peer frame. The same facts as the Digitakt II and Digitone II prove in ../wave-fine-words.device.test.ts; only the firmware shows what these paths do to a word.
// The Syntakt's LFO is not covered: whether it can reach a custom machine's START is open (a destination of the stock page, not of SHOT).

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

  test('the playback of a p-lock turned from a fine base reaches the voice with its low byte', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 0);
      const startEnc = enc(ENCODER.start);
      const stored = () => storedKnobWord(rt, device, SHOT_TRACK, POSITION.start);
      const turns = scheduledTurns(rt.session, rt.clock);
      await poke(rt, POSITION.start, FINE_START);
      // the stock filter swallows the first counts after rest (finding 201): turn START up and back so that the lock turn below comes through, then put the fine base back
      await turns.turnUntilMoved(startEnc, stored, STEP);
      await turns.turnUntilMoved(startEnc, stored, -STEP);
      await poke(rt, POSITION.start, FINE_START);
      await tapMode(rt, 'RECORD');
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'the trig press keeps the first page'));
      const stepKey = rt.session.key(`TRIG ${SHOT_TRACK}`);
      await rt.session.client.inputButton(stepKey, true);
      // the lock exists only if the turn came through: on this device the held-key turn also writes the live word (finding 202), so the stored word leaves the fine base
      const locked = (await turns.turnUntilMoved(startEnc, stored, STEP)).value;
      expect(locked, 'the turn under the held step key moved START, so the step has a lock').toBeGreaterThan(FINE_START);
      await rt.session.client.inputButton(stepKey, false);
      await tapMode(rt, 'RECORD');
      await tapMode(rt, 'PLAY');
      const seen: string[] = [];
      await pollEmulated(
        rt.session,
        async () => {
          const word = await peerKnobWord(rt, device, SHOT_TRACK, POSITION.start);
          seen.push(word.toString(16));
          return word;
        },
        (w) => (w & 0xff) === 0x12 && w !== FINE_START,
        { emulatedMs: 8000, intervalMs: 20, message: () => `the voice never gets a p-locked START with low byte 12; last reads ${seen.slice(-8).join(' ')}` },
      );
      await tapMode(rt, 'PLAY');
      // the sequencer restores the base word once the locked step is past (finding 202)
      await pollEmulated(rt.session, stored, (w) => w === FINE_START, { emulatedMs: 3000, intervalMs: 50, message: 'the base word is back after the locked step' });
    });
  });
});
