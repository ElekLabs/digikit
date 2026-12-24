import { describeOn } from '@digi/regression/runtime/devices.ts';
import { pokeHalfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { area, grid } from '@digi/regression/runtime/glyph-screen.ts';
import { knobIndex, soundObjectAddress, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { emulatorClock, scheduledTurns, waitClock } from '@digi/test-support';
import { expect, test } from 'vitest';
import { ENCODER, overlayAt } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, STOCK_TRACK, WAVE_ENCODER, device, enc, onScreen, overlay, pageTo, secondPageRig, settled, sourceView } from './second-page-rig.ts';

// SHOT's wave page is the second page of the SRC view on the Syntakt, as on the other devices. The firmware has one view for every track: the machines service writes its page
// count from the machine type of the current track (`SourcePages`) and answers the knob codes of the second page. Written, not run: batch with the device runs of the pages work.
// The first page is the stock SYN page with SHOT's overlay (its slot glyph, overlay-screen.ts); the wave page is a wide canvas without it, so "the overlay is gone" is how the test
// tells the wave page is drawn. The first page's knobs are the bindings of SHOT's overlay page (ENC B PLAY, D SMP, E START, H END, as on the other devices) and the wave page binds START to ENC E and END to ENC H: a turn that
// reaches the wrong page's code, or the stock layout, moves the wrong word.

// The fine words case. A fine word of START and END (a raw word whose low byte is not zero; a word is unit * 256) must come through what the firmware does with a stored word, because
// the zoomed wave page leaves such words in the sound object (the fine turn case of smp-turn.device.test.ts). The Syntakt's path proven here: a project save and load. Only the
// firmware shows what it does to a word.
// Open [O], not proven: a p-lock and an LFO on a fine START. In GRID RECORDING a turn under the held step key changes no stored word on this device (measured on ENC B, D, E and H), and the
// peer frame never showed another START than the base while the step played, so no lock was seen to exist; the lock lane is the stock setter's (finding 200: 0x48 words a step) and has no reader here yet.
// The Syntakt's LFO: whether it can reach a custom machine's START is open (a destination of the stock page, not of SHOT).

const FINE_START = 0x3412;
const FINE_END = 0x5634;
const STEP = 4; // detents of one unit of the stock encoder

describeOn('st', 'SHOT second page on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT second page');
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
        const others = all.map((o, i) => i).filter((i) => all[i] !== k);
        expect(others.map((i) => after[i]), `a turn of ${k.toUpperCase()} leaves the other three`).toEqual(others.map((i) => before[i]));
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
      // the plot is the zero line until the overview has landed (about a second): the readout is compared against the finished page
      await settled(rt, (s) => { const c = plotColumns(s); return c.above >= 10 && c.below >= 10; }, 'the plot has peaks above and below the centre line');
      const before = await grid(rt.session);
      const turns = scheduledTurns(rt.session, rt.clock);
      // the readout sits under the plot at the right: the rows below the plot's bottom rail (y 47), right of the labels; the plot itself is drawn from the overview at x1.0 and from windows when zoomed, so it is not part of the readout
      const readout = (s: boolean[][]) => area(s, 64, 49, 64, 15);
      // the stock encoder filter (finding 201) swallows the first counts of a burst from rest: one event at a time until the drawn readout shows the zoom asked for
      const zoom = enc(WAVE_ENCODER.zoom);
      const screen = () => grid(rt.session);
      const zoomed = (await turns.turnUntil(zoom, screen, (s) => readout(s) !== readout(before), 4)).value;
      await turns.turnUntil(zoom, screen, (s) => readout(s) === readout(before), -4);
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

  // Last: the case saves and loads the project of the shared session.
  const poke = async (rt: Parameters<typeof storedKnobWord>[0], position: number, value: number) => {
    const at = (await soundObjectAddress(rt, device, SHOT_TRACK)) + 0x14 + 2 * knobIndex(device, position);
    await pokeHalfword(rt.session, at, value);
  };

  test('fine words: a project save and load give a fine START and END back', async () => {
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
