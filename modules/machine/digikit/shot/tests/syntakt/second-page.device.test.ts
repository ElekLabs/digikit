import { landOnPage } from '@digi/regression/runtime/machine-list.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { pollUntil, scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { overlayAt } from './overlay-screen.ts';
import { OTHER_SHOT_TRACK, POSITION, SHOT_TRACK, STOCK_TRACK, WAVE_ENCODER, enc, secondPageRig, tap } from './second-page-rig.ts';

// SHOT's wave page is the second page of the SRC view on the Syntakt, as on the other devices. The firmware has one view for every track: the machines service writes its page
// count from the machine type of the current track (`SourcePages`) and answers the knob codes of the second page. Written, not run: batch with the device runs of the pages work.
// The first page is the stock SYN page with SHOT's overlay (two frames, overlay-screen.ts); the wave page is a wide canvas without it, so "the overlay is gone" is how the test
// tells the wave page is drawn. The knob of SHOT's START sits at ENC C on the first page and at ENC E on the wave page, END at ENC D and ENC H: a turn that reaches the wrong
// page's code moves the wrong word.

describeOn('st', 'SHOT second page on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT second page');
  const settled = (rt: Parameters<Parameters<typeof withShot>[1]>[0]['rt'], find: (s: boolean[][]) => boolean, message: string) =>
    pollUntil(rt.clock, () => grid(rt.session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });

  test('the SYN key pages to the wave page of a SHOT track and back; a stock track has one page', async () => {
    await withShot([SHOT_TRACK], async ({ rt, watch, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await settled(rt, (s) => overlayAt(s) !== undefined, 'page one: the overlay is drawn');
      await rt.ui.tap('SYN', tap);
      await settled(rt, (s) => overlayAt(s) === undefined, 'page two: the wave page is drawn over the page');
      await rt.ui.tap('SYN', tap);
      await settled(rt, (s) => overlayAt(s) !== undefined, 'the key pages back to the first page');
      // the page index is clamped when the track changes: on page two, a stock track shows its one page
      await rt.ui.tap('SYN', tap);
      await settled(rt, (s) => overlayAt(s) === undefined, 'page two again');
      await rt.ui.tap(`TRIG ${STOCK_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      const stock = await grid(rt.session);
      await rt.ui.tap('SYN', tap);
      expect(await grid(rt.session), 'the SYN key does nothing on a stock track (one page)').toEqual(stock);
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await settled(rt, (s) => overlayAt(s) !== undefined, 'back on SHOT the index was clamped to the first page');
    });
  });

  test('a turn on the wave page changes the wave page parameter, not the first page one', async () => {
    await withShot([SHOT_TRACK], async ({ rt, watch, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await rt.ui.tap('SYN', tap);
      await settled(rt, (s) => overlayAt(s) === undefined, 'the wave page is drawn');
      const start0 = await word(SHOT_TRACK, POSITION.start);
      const play0 = await word(SHOT_TRACK, POSITION.play);
      const turns = scheduledTurns(rt.session, rt.clock);
      // ENC E is START on the wave page and PLAY on the first page
      await turns.burst(enc(WAVE_ENCODER.start), 1, 1);
      await pollEmulated(rt.session, () => word(SHOT_TRACK, POSITION.start), (n) => n === start0 + 1, { emulatedMs: 4000, message: 'START moves' });
      expect(await word(SHOT_TRACK, POSITION.play), 'PLAY (the first page parameter of that knob) stays').toBe(play0);
      const end0 = await word(SHOT_TRACK, POSITION.end);
      await turns.burst(enc(WAVE_ENCODER.end), 1, 1);
      await pollEmulated(rt.session, () => word(SHOT_TRACK, POSITION.end), (n) => n === end0 + 1, { emulatedMs: 4000, message: 'END moves' });
    });
  });

  test('a turn under the held step key on the wave page records no base change', async () => {
    await withShot([SHOT_TRACK], async ({ rt, watch, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await rt.ui.tap('SYN', tap);
      await settled(rt, (s) => overlayAt(s) === undefined, 'the wave page is drawn');
      const before = [await word(SHOT_TRACK, POSITION.start), await word(SHOT_TRACK, POSITION.play)];
      const stepKey = rt.session.key(`TRIG ${SHOT_TRACK}`);
      await rt.session.client.inputButton(stepKey, true);
      await scheduledTurns(rt.session, rt.clock).burst(enc(WAVE_ENCODER.start), 1, 1);
      await rt.session.client.inputButton(stepKey, false);
      expect([await word(SHOT_TRACK, POSITION.start), await word(SHOT_TRACK, POSITION.play)], 'a p-lock turn leaves the base words: START is the locked parameter, PLAY is not touched').toEqual(before);
      // [O] the lock's parameter (START, not PLAY) is read back once a step-lock reader exists for the Syntakt; the held-trig path is the one the stock page uses for the code
    });
  });

  test('the multi-track edit writes the wave page parameter of each SHOT track and nothing on a stock track', async () => {
    await withShot([SHOT_TRACK, OTHER_SHOT_TRACK], async ({ rt, watch, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await landOnPage(rt, watch, 'SYN', base);
      await rt.ui.tap('SYN', tap);
      await settled(rt, (s) => overlayAt(s) === undefined, 'the wave page is drawn');
      const read = async () => [
        await word(SHOT_TRACK, POSITION.start),
        await word(OTHER_SHOT_TRACK, POSITION.start),
        await word(OTHER_SHOT_TRACK, POSITION.play),
        await word(STOCK_TRACK, POSITION.start),
        await word(STOCK_TRACK, POSITION.play),
      ];
      const before = await read();
      // multi-track edit: the other tracks' keys held with the edited one (the device's own gesture)
      const keys = [OTHER_SHOT_TRACK, STOCK_TRACK].map((t) => rt.session.key(`TRIG ${t}`));
      for (const k of keys) await rt.session.client.inputButton(k, true);
      await scheduledTurns(rt.session, rt.clock).burst(enc(WAVE_ENCODER.start), 1, 1);
      for (const k of keys) await rt.session.client.inputButton(k, false);
      const after = await read();
      expect(after[0], 'the page track: START moves').toBe(before[0]! + 1);
      expect(after[1], 'the other SHOT track: START moves').toBe(before[1]! + 1);
      expect(after[2], 'the other SHOT track: PLAY (the first page code of that knob) stays').toBe(before[2]);
      expect([after[3], after[4]], 'the stock track: the edit writes nothing').toEqual([before[3], before[4]]);
    });
  });
});
