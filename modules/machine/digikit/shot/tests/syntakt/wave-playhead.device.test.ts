import path from 'node:path';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { repoRoot, scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { ENCODER, enc } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, onScreen, overlay, pageTo, secondPageRig, sourceView } from './second-page-rig.ts';
import { NOTE_SECONDS, expectLineOnlyForTheSlotPlayed, expectLoopFadesOut, expectPlayhead, tapMode, toneWav } from '../wave-playhead.ts';

// SHOT's wave page draws a line where the voice of its track is playing, on the Syntakt as on the other devices (../wave-playhead.device.test.ts). The peer voice publishes the frame in a mailbox
// word, the machines service publishes the track while the page is on top and redraws it while the voice sounds. A real TRIG press plays the note; before it the plot is still, while it sounds a
// line shows and moves later, and when the note ends it is gone. Frames with the line are saved (4x PNG) to the folder named by DK_WAVE_FRAMES (default out/wave-frames).

// The pool has two entries, both naming the store file: every backing has a window source and the overview is the one of the entry on the screen, so the plot is the waveform for both.
describeOn('st', 'SHOT wave page playhead on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT wave playhead', toneWav(NOTE_SECONDS));

  test('a note draws a line that moves later and is gone when the note ends', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 1);
      await expectPlayhead(rt.session, {
        trig: (until) => rt.ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: 'st-playhead',
      });
      await pageTo(rt, view, 0); // the tests share one session: the next one starts on the first page
    });
  });

  // SMP locked on a step to the second entry: the voice plays entry 1 while the page shows entry 0. The lock is made on the first page (SHOT's overlay): GRID RECORDING, a trig, the step key held
  // while SMP turns by one unit; the SYN key pages to the wave page. The page word on the Syntakt is the live word (finding 202: the held-key turn writes it and the sequencer's lock writes it
  // while the step plays): the test holds the rule "a line exactly when the page shows the entry that sounds" against the word it reads (see expectLineOnlyForTheSlotPlayed).
  test('a step locked to another slot draws no line until the page shows that slot', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 0);
      const smpOf = () => word(SHOT_TRACK, POSITION.smp);
      const smpEnc = enc(ENCODER.smp);
      const STEP = 4; // detents of one unit of the stock encoder
      const turns = scheduledTurns(rt.session, rt.clock);
      expect(await smpOf(), 'the page shows entry 0').toBe(0);
      // the stock filter swallows the first counts after rest (finding 201): turn SMP up and back so that the lock turn below comes through
      expect((await turns.turnUntilMoved(smpEnc, smpOf, STEP)).value, 'a turn moves SMP to entry 1').toBe(1);
      expect((await turns.turnUntilMoved(smpEnc, smpOf, -STEP)).value, 'a turn moves SMP back to entry 0').toBe(0);
      await tapMode(rt, 'RECORD');
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'the trig press keeps the first page'));
      const stepKey = rt.session.key(`TRIG ${SHOT_TRACK}`);
      await rt.session.client.inputButton(stepKey, true);
      await turns.burst(smpEnc, 1, STEP);
      await rt.session.client.inputButton(stepKey, false);
      await tapMode(rt, 'RECORD');
      // the held-key turn wrote the lock and, on this device, the live word: the base entry the page shows is entry 0 again once the sequencer has restored it
      await pageTo(rt, view, 1);
      await expectLineOnlyForTheSlotPlayed(rt.session, {
        play: () => tapMode(rt, 'PLAY'),
        shown: smpOf,
        show: async () => {
          await pageTo(rt, view, 0);
          const now = await smpOf();
          expect(now === 1 ? now : (await turns.turnUntilMoved(smpEnc, smpOf, (1 - now) * STEP)).value, 'the page now shows entry 1').toBe(1);
          await pageTo(rt, view, 1);
        },
        stop: () => tapMode(rt, 'PLAY'),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: 'st-lock',
      });
    });
  });

  // A looping note: PLAY on REV.L (word 1). Nothing in the voice ends a loop, so the line moves through the AMP release after the key-up and goes away when the stock amp has faded out: the
  // voice host ends the voice then (docs/findings/215). The first page holds PLAY (ENC B), the wave page the plot.
  test('a looped note fades out after the key-up and the line is gone when the tail has faded', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 0);
      const turns = scheduledTurns(rt.session, rt.clock);
      const playOf = () => word(SHOT_TRACK, POSITION.play);
      for (const want of [2, 1]) expect((await turns.turnUntilMoved(enc(ENCODER.play), playOf, -4)).value, `a turn moves PLAY to ${want}`).toBe(want);
      await pageTo(rt, view, 1);
      await expectLoopFadesOut(rt.session, {
        trig: (until) => rt.ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: 'st-loop',
      });
      await pageTo(rt, view, 0);
    });
  });
});
