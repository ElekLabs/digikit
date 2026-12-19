import { describeOn } from '@digi/regression/runtime/devices.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { ENCODER } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, WAVE_ENCODER, device, enc, onScreen, overlay, pageTo, secondPageRig, settled, sourceView } from './second-page-rig.ts';
import { markerColumn } from '../wave-playhead.ts';

// The wave page turns START and END in fine steps once it is zoomed in (the page sets the turn scale of its encoders from the zoom, `dk_machine_page_set_turn_scale`), and the first page
// keeps whole units. Only the firmware shows it: the stored word is the firmware's, the turn reaches it through the firmware's own setter, the marker is drawn by the page. One fact on a real
// page: on the first page a turn of START leaves a word of whole units (low byte 0); on the wave page, zoomed in, the next turn gives a word with a low byte that is not zero, less than a unit
// further on, and the marker on the plot moves by a few columns at most.

describeOn('st', 'SHOT fine START turn on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT fine turn', undefined, 'cold') // cold: the zoom and its fine turn scale follow the loaded sample, which the link model does not store;

  test('the first page turns START in whole units; the wave page, zoomed in, in fine steps that move the marker by about a column', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt, base.object);
      const raw = () => storedKnobWord(rt, device, SHOT_TRACK, POSITION.start);
      const turns = scheduledTurns(rt.session, rt.clock);

      await pageTo(rt, view, 0);
      const whole = (await turns.turnUntilMoved(enc(ENCODER.start), raw, 4)).value;
      expect(whole & 0xff, `a turn on the first page moves START by whole units (word ${whole.toString(16)})`).toBe(0);
      expect(whole, 'START moved up').toBeGreaterThan(0);

      await pageTo(rt, view, 1);
      // 16 steps of the zoom are a ratio of 4: a column is about 85 raw words, below the unit of 256
      const unzoomed = await grid(rt.session);
      await turns.burst(enc(WAVE_ENCODER.zoom), 4, 4);
      // the page sets its turn scale when it draws: the frame that shows the zoom is the one after which a turn is fine
      await settled(rt, (s) => s.some((row, y) => row.some((lit, x) => lit !== unzoomed[y]![x])), 'the zoom is drawn');
      // the active marker (START after the page was entered) is the one solid line over the full height of the plot; zooming keeps it where it is on the plot, so the column is the
      // same before and after the zoom, whichever redraw has been made
      const shot = await grid(rt.session);
      const before = markerColumn(shot);
      expect(before, 'the START marker is on the plot').toBeDefined();
      const fine = (await turns.turnUntilMoved(enc(WAVE_ENCODER.start), raw, 4)).value;
      const step = fine - whole;
      expect(fine & 0xff, `a turn on the zoomed wave page leaves a low byte (word ${fine.toString(16)})`).not.toBe(0);
      expect(step, `the turn moved START less than one unit (by ${step})`).toBeGreaterThan(0);
      expect(step).toBeLessThan(256);
      // the word is stored; the page draws the marker at its next redraw
      const after = markerColumn(await settled(rt, (s) => {
        const column = markerColumn(s);
        return column !== undefined && column !== before;
      }, 'the marker moves on the plot'));
      expect(Math.abs(after! - before!), `the marker moved by a few columns (from ${before} to ${after})`).toBeLessThanOrEqual(3);
      await pageTo(rt, view, 0); // the tests share one session: the next one starts on the first page
    });
  });
});
