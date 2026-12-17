import path from 'node:path';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { repoRoot } from '@digi/test-support';
import { test } from 'vitest';
import { overlayAt } from './overlay-screen.ts';
import { SHOT_TRACK, onScreen, secondPageRig, sourceView } from './second-page-rig.ts';
import { NOTE_SECONDS, expectPlayhead, toneWav } from '../wave-playhead.ts';

// SHOT's wave page draws a line where the voice of its track is playing, on the Syntakt as on the other devices (../wave-playhead.device.test.ts). The peer voice publishes the frame in a mailbox
// word, the machines service publishes the track while the page is on top and redraws it while the voice sounds. A real TRIG press plays the note; before it the plot is still, while it sounds a
// line shows and moves later, and when the note ends it is gone. Frames with the line are saved (4x PNG) to the folder named by DK_WAVE_FRAMES (default out/wave-frames).

describeOn('st', 'SHOT wave page playhead on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT wave playhead', toneWav(NOTE_SECONDS), 1);

  test('a note draws a line that moves later and is gone when the note ends', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, (s) => overlayAt(s) !== undefined, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      // the firmware drops a SYN press that follows another within about 800 ms: press again until the view is on the wave page
      for (let attempt = 0; (await view.page()) !== 1; attempt++) {
        if (attempt === 4) throw new Error('the SYN key did not move the view to the wave page');
        await rt.ui.tap('SYN', { until: { state: () => view.page(), done: (p) => p === 1, what: 'the SYN key moves the view to the wave page', withinMs: 1500 } }).catch(() => undefined);
      }
      await pollEmulated(rt.session, () => grid(rt.session), (s) => overlayAt(s) === undefined, { emulatedMs: 4000, message: 'the wave page is drawn' });
      await expectPlayhead(rt.session, {
        trig: (until) => rt.ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: 'st-playhead',
      });
    });
  });
});
