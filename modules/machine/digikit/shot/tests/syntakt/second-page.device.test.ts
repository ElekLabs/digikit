import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { area, grid } from '@digi/regression/runtime/glyph-screen.ts';
import { emulatorClock, pollUntil, scheduledTurns, waitClock } from '@digi/test-support';
import { expect, test } from 'vitest';
import { ENCODER, overlayAt } from './overlay-screen.ts';
import { OTHER_SHOT_TRACK, POSITION, SHOT_TRACK, STOCK_TRACK, WAVE_ENCODER, enc, onScreen, secondPageRig, sourceView } from './second-page-rig.ts';

// SHOT's wave page is the second page of the SRC view on the Syntakt, as on the other devices. The firmware has one view for every track: the machines service writes its page
// count from the machine type of the current track (`SourcePages`) and answers the knob codes of the second page. Written, not run: batch with the device runs of the pages work.
// The first page is the stock SYN page with SHOT's overlay (its slot glyph, overlay-screen.ts); the wave page is a wide canvas without it, so "the overlay is gone" is how the test
// tells the wave page is drawn. The first page's knobs are the bindings of SHOT's overlay page (ENC B PLAY, D SMP, E START, H END, as on the other devices) and the wave page binds START to ENC E and END to ENC H: a turn that
// reaches the wrong page's code, or the stock layout, moves the wrong word.

describeOn('st', 'SHOT second page on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT second page');
  const overlay = (s: boolean[][]) => overlayAt(s) !== undefined;
  const settled = (rt: Parameters<Parameters<typeof withShot>[1]>[0]['rt'], find: (s: boolean[][]) => boolean, message: string) =>
    pollUntil(rt.clock, () => grid(rt.session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });

  type Ctx = Parameters<Parameters<typeof withShot>[1]>[0];
  /** Presses the SYN key and waits until the firmware view shows page `n`, then until the screen holds still: a frame without the overlay alone is also a page still being drawn. */
  const pageTo = async (rt: Ctx['rt'], view: Awaited<ReturnType<typeof sourceView>>, n: number) => {
    // the tests of this file share one session, so the view keeps the page the last test left
    const shown = (s: boolean[][]) => overlay(s) === (n === 0);
    if ((await view.page()) === n) return void (await settled(rt, shown, `page ${n} is drawn`));
    // measured: the firmware drops a SYN press that follows another within about 800 ms (a press 400 ms after one moves the page once, not twice)
    await waitClock(emulatorClock(rt.session), 1000); // the firmware drops a key pressed within about 800 ms of the last
    await rt.ui.tap('SYN', { until: { state: () => view.page(), done: (p) => p === n, what: `the SYN key moves the view to page ${n}`, withinMs: 10_000 } });
    await pollEmulated(rt.session, () => view.page(), (p) => p === n, { emulatedMs: 4000, message: `the SYN key moves the view to page ${n}` });
    await settled(rt, shown, `page ${n} is drawn`);
  };

  test('the SYN key pages to the wave page of a SHOT track and back; a stock track has one page', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await settled(rt, (s) => overlayAt(s) !== undefined, 'page one: the overlay is drawn');
      await pageTo(rt, view, 1);
      await settled(rt, (s) => overlayAt(s) === undefined, 'page two: the wave page is drawn over the page');
      await pageTo(rt, view, 0);
      await settled(rt, (s) => overlayAt(s) !== undefined, 'the key pages back to the first page');
      // the page index is clamped when the track changes: on page two, a stock track shows its one page
      await pageTo(rt, view, 1);
      await rt.ui.tap(`TRIG ${STOCK_TRACK}`, { until: { state: () => view.page(), done: (p) => p === 0, what: 'the stock track clamps the page index to its one page', withinMs: 10_000 } });
      await waitClock(emulatorClock(rt.session), 1000); // the firmware drops a key pressed within about 800 ms of the last
      await rt.ui.tap('SYN', { until: { state: () => view.page(), done: (p) => p === 0, what: 'the SYN key is taken on the stock track' } });
      // the index is the view's, shared by the tracks: back on SHOT it is still the first page only if the SYN key did not page the stock track (the later input's result follows the earlier one)
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'back on SHOT the index is the first page: the SYN key did not page the stock track'));
      expect(await view.page(), 'the SYN key does not page on a stock track').toBe(0);
    });
  });

  test('the first page knobs are the overlay bindings: B turns PLAY, D SMP, E START, H END', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 0);
      await settled(rt, (s) => overlayAt(s) !== undefined, 'the first page is drawn');
      const turns = scheduledTurns(rt.session, rt.clock);
      const all = ['smp', 'start', 'end', 'play'] as const;
      const read = async () => Promise.all(all.map((k) => word(SHOT_TRACK, POSITION[k])));
      // PLAY (default FWD, 3 of 0..3) and END start at their maximum, so they turn down; SMP and START turn up
      const turn = { play: -1, smp: 1, start: 1, end: -1 } as const;
      for (const k of ['play', 'smp', 'start', 'end'] as const) {
        const before = await read();
        // the stock encoder filter (finding 201) swallows the first counts: turn until the word moves, and assert the direction, not a step
        const at = all.indexOf(k);
        const moved = await turns.turnUntilMoved(enc(ENCODER[k]), async () => (await read())[at]!, turn[k] * 4);
        expect(Math.sign(moved.value - before[at]!), `ENC ${'ABCDEFGH'[ENCODER[k]]} turns ${k.toUpperCase()} ${turn[k] > 0 ? 'up' : 'down'}`).toBe(turn[k]);
        const after = await read();
        all.forEach((other, i) => {
          if (other !== k) expect(after[i], `a turn of ${k.toUpperCase()} leaves ${other.toUpperCase()}`).toBe(before[i]);
        });
      }
    });
  });

  test('a turn on the wave page changes the wave page parameter and no other', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 1);
      await settled(rt, (s) => overlayAt(s) === undefined, 'the wave page is drawn');
      const start0 = await word(SHOT_TRACK, POSITION.start);
      const play0 = await word(SHOT_TRACK, POSITION.play);
      const turns = scheduledTurns(rt.session, rt.clock);
      // ENC E is START on the wave page; PLAY (ENC B on the first page) is not touched
      const startMoved = await turns.turnUntilMoved(enc(WAVE_ENCODER.start), () => word(SHOT_TRACK, POSITION.start), 4);
      expect(startMoved.value, 'START moves up').toBeGreaterThan(start0);
      expect(await word(SHOT_TRACK, POSITION.play), 'PLAY stays').toBe(play0);
      const end0 = await word(SHOT_TRACK, POSITION.end);
      // END starts at its maximum, so the turn goes down
      const endMoved = await turns.turnUntilMoved(enc(WAVE_ENCODER.end), () => word(SHOT_TRACK, POSITION.end), -4);
      expect(endMoved.value, 'END moves down').toBeLessThan(end0);
      await pageTo(rt, view, 0); // the tests share one session: the next one starts on the first page
    });
  });

  /** The wave page's plot: the row with the centre line, then the columns that have lit pixels at least 4 rows above and at least 4 rows below it. Markers are two columns; a drawn waveform is many. */
  const plotColumns = (screen: boolean[][]) => {
    const lit = (y: number) => screen[y]!.filter(Boolean).length;
    let centre = 0;
    for (let y = 0; y < 40; y++) if (lit(y) > lit(centre)) centre = y;
    let above = 0;
    let below = 0;
    for (let x = 0; x < screen[0]!.length; x++) {
      if (screen.slice(Math.max(0, centre - 14), centre - 3).some((row) => row[x])) above++;
      if (screen.slice(centre + 4, centre + 15).some((row) => row[x])) below++;
    }
    return { above, below };
  };

  test('the wave page draws the loaded sample: peaks above and below the centre line', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 1);
      // the Syntakt's overview is the entry loaded last, asked again until it is this one's: a flat line is the failure
      const screen = await settled(rt, (s) => { const c = plotColumns(s); return c.above >= 10 && c.below >= 10; }, 'the plot has peaks above and below the centre line');
      expect(plotColumns(screen).above).toBeGreaterThanOrEqual(10);
      await pageTo(rt, view, 0); // the tests share one session: the next one starts on the first page
    });
  });

  test('ZOOM (ENC G, a local control of the wave page) turns on the Syntakt and repaints the readout', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 1);
      await settled(rt, (s) => overlayAt(s) === undefined, 'the wave page is drawn');
      const before = await grid(rt.session);
      const turns = scheduledTurns(rt.session, rt.clock);
      // the readout sits under the plot at the right: it is the part of the screen below the centre line's plot rows, right of the labels
      const readout = (s: boolean[][]) => area(s, 64, 40, 64, 24);
      await turns.burst(enc(WAVE_ENCODER.zoom), 1, 4);
      const zoomed = await settled(rt, (s) => readout(s) !== readout(before), 'a turn of ZOOM changes the readout');
      await turns.burst(enc(WAVE_ENCODER.zoom), 1, -4);
      await settled(rt, (s) => readout(s) === readout(before), 'turning back restores x1.0');
      expect(readout(zoomed)).not.toBe(readout(before));
      await pageTo(rt, view, 0); // the tests share one session: the next one starts on the first page
    });
  });

  test('a turn under the held step key on the wave page records no base change', async () => {
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 1);
      await settled(rt, (s) => overlayAt(s) === undefined, 'the wave page is drawn');
      const before = [await word(SHOT_TRACK, POSITION.start), await word(SHOT_TRACK, POSITION.play)];
      const stepKey = rt.session.key(`TRIG ${SHOT_TRACK}`);
      await rt.session.client.inputButton(stepKey, true);
      await scheduledTurns(rt.session, rt.clock).burst(enc(WAVE_ENCODER.start), 1, 1);
      await rt.session.client.inputButton(stepKey, false);
      expect([await word(SHOT_TRACK, POSITION.start), await word(SHOT_TRACK, POSITION.play)], 'a p-lock turn leaves the base words: START is the locked parameter, PLAY is not touched').toEqual(before);
      // [O] the lock's parameter (START, not PLAY) is read back once a step-lock reader exists for the Syntakt; the held-trig path is the one the stock page uses for the code
      await pageTo(rt, view, 0); // the tests share one session: the next one starts on the first page
    });
  });

  // [O] skipped: no key gesture of the Syntakt reaches the multi-track edit here. Measured on the wave page with SHOT on tracks 3 and 4: a turn alone writes START of the
  // selected track (three turns, +3), and a turn under TRK held + TRIG 4, TRIG 3 + TRIG 4 held, FUNC + TRIG 4 held, or TRK then TRIG 4 tapped writes no base word on either track
  // (the held-key turn is the p-lock path). The firmware's selection mask (Project+0x15e2, written through a virtual setter with no direct caller) is set by a gesture not found
  // yet. The per-track code lookup the hook answers is covered by the `SourcePages::multi_code` unit tests.
  test.skip('the multi-track edit writes the wave page parameter of each SHOT track and nothing on a stock track', async () => {
    await withShot([SHOT_TRACK, OTHER_SHOT_TRACK], async ({ rt, base, word }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page (the SYN key would page on a SHOT track)'));
      const view = await sourceView(rt, base.object);
      await pageTo(rt, view, 1);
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
