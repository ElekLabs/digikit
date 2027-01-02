import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { area, found, glyphById, glyphSet, grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { pollUntil, scheduledTurns } from '@digi/test-support';
import { expect, test } from 'vitest';
import { markerColumn } from '../wave-playhead.ts';
import { ENCODER } from './overlay-screen.ts';
import { POSITION, SHOT_TRACK, WAVE_ENCODER, device, enc, onScreen, overlay, pageTo, secondPageRig, settled, sourceView } from './second-page-rig.ts';
import { usesRealDspFor } from '@digi/test-support/device';

usesRealDspFor('the slot cell and the zoom follow the sample that the peer program has loaded');

// A turn of SHOT's SMP encoder steps the sample slot on the Syntakt as on the Digitakt II and Digitone II: SMP is latched (read at note-on) and its range is 0 .. 15, and the
// pool holds samples in slots 0 and 1. The Syntakt's stock turn handler maps the encoder to a parameter code and the firmware's setter stores the word: only the firmware
// shows that the turn reaches the sound object (finding 170), so the test turns the encoder, reads SMP as the sound object stores it, and checks that the overlay's slot cell (the slot icon and the number beside it) repaints (the service owns the turn and the draw of its rows; the overlay replaces the knob cells of TUNE, PLAY and SMP).

// The fine turn case. The wave page turns START and END in fine steps once it is zoomed in (the page sets the turn scale of its encoders from the zoom, `dk_machine_page_set_turn_scale`), and the first page
// keeps whole units. Only the firmware shows it: the stored word is the firmware's, the turn reaches it through the firmware's own setter, the marker is drawn by the page. One fact on a real
// page: on the first page a turn of START leaves a word of whole units (low byte 0); on the wave page, zoomed in, the next turn gives a word with a low byte that is not zero, less than a unit
// further on, and the marker on the plot moves by a few columns at most.

const SLOT_AREA = { w: 22, h: 17 } as const; // the slot icon with a two-digit number (as in the shared smp-turn test)

describeOn('st', 'SHOT SMP turn and fine START turn on the Syntakt', () => {
  const profile = deviceProfile(device);
  // cold: the slot cell shows the number once the peer has loaded the slot's sample, and the zoom and its fine turn scale follow the loaded sample; the link model stores no PCM
  const { withShot } = secondPageRig('SHOT SMP turn', undefined, 'cold');

  // First, on the boot's own sounds: the fine turn case starts with INIT TRACK SOUND, so it takes nothing from this one.
  test('SMP turn: a turn of SMP steps the slot and the next trigger carries it', async () => {
    await withShot(
      [SHOT_TRACK],
      async ({ rt }) => {
        const { session, ui } = rt;
        const smpPosition = profile.modules!.knobs!.param_slots![0]!;
        const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
        expect(await smpOf(), 'SHOT starts with its default SMP').toBe(0);
        const smpEnc = enc(ENCODER.smp); // the overlay's bindings decide the knob (D); smpPosition is only where the word is stored

        // the overlay's slot cell: the slot icon with the slot number beside it (the same reading as the shared smp-turn test)
        const drawn = (screen: boolean[][]) => placeOf(screen, 'play/slot', true) !== undefined;
        // TRIG shows the SRC page, whose first page is the SYN page; the SYN key would page on a SHOT track
        await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { state: () => grid(session), done: drawn, what: 'the SRC page of SHOT shows the slot icon', withinMs: 10_000 } });
        const slotAt = placeOf(await grid(session), 'play/slot', true)!;
        // while the peer loads the slot's sample the cell shows one row of dots beside the icon, not the number: a picture to compare with is taken only with the number in it
        const numbered = (screen: boolean[][]) =>
          screen.slice(slotAt.y, slotAt.y + slotAt.h).filter((row) => row.slice(slotAt.x + slotAt.w, slotAt.x + SLOT_AREA.w).some(Boolean)).length > 1;
        const slotArea = (screen: boolean[][]) => area(screen, slotAt.x, slotAt.y, SLOT_AREA.w, slotAt.h);
        const cellSettled = (find: (screen: boolean[][]) => boolean, message: string) =>
          pollUntil(rt.clock, () => grid(session), find, { withinMs: 10_000, intervalMs: 250, message: () => message });
        const slot0 = slotArea(await cellSettled(numbered, 'the slot cell shows the number of slot 0'));
        const turns = scheduledTurns(session, rt.clock);
        // the stock filter (finding 201) swallows the first counts after rest and after each step: turn until a step comes through
        expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'a turn of +1 on SMP moves it to slot 1').toBe(1);
        const slot1 = slotArea(await cellSettled((s) => numbered(s) && slotArea(s) !== slot0, 'the slot cell shows the number of slot 1 after a turn of +1'));
        expect((await turns.turnUntilMoved(smpEnc, smpOf, -4)).value, 'a turn of -1 on SMP moves it back to slot 0').toBe(0);
        await cellSettled((s) => slotArea(s) === slot0, 'the slot cell shows slot 0 again');
        expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'slot 1 again').toBe(1);
        await cellSettled((s) => slotArea(s) === slot1, 'the slot cell shows slot 1 again');
        // TUNE is on the page once: SHOT's pitch parameter is mapped onto the stock TUNE knob (position tune_slot), not shown beside it. The stock knob's word is the
        // pitch the peer folds into the note, and a turn of it moves the knob the page draws (device data decides the position, never the device name).
        const tuneGlyph = glyphById(glyphSet(), 'widget/tune');
        const tunePosition = profile.adapter!.peer_audio!.tune_slot;
        const tuneEnc = `ENC ${'ABCDEFGH'[tunePosition]}`;
        const tuneOf = async () => await storedKnobWord(rt, device, SHOT_TRACK, tunePosition);
        const places = (screen: boolean[][]) => new Set(found(screen, tuneGlyph).map((h) => `${h.x},${h.y}`)).size;
        expect(places(await grid(session)), 'one pitch knob on the page').toBe(1);
        const tune0 = await tuneOf();
        // TUNE has the stock encoder filter too (finding 201: from rest the first counts are swallowed): turn until it moves, and assert the direction, not a step
        const moved = await turns.turnUntilMoved(tuneEnc, tuneOf);
        expect(moved.value, 'a turn of +1 on the stock TUNE knob raises its word, which the peer folds into SHOT\'s pitch').toBeGreaterThan(tune0);
        await pollUntil(rt.clock, () => grid(session), (screen) => places(screen) === 1, {
          withinMs: 10_000,
          intervalMs: 250,
          message: () => 'one pitch knob on the page after the turn',
        });
        // a turn with a step key held is the stock page's: the service leaves it alone and stock's sound-parameter setter writes the live word and records the p-lock (finding 202;
        // with no sequencer running nothing restores the word). The step key is the selected track's own TRIG key: on the Syntakt the TRIG keys also select the track, so another
        // track's key would move the page off SHOT and prove nothing. The turn moves the word by the stock step of one slot, from where the free turns left it.
        const stepKey = session.key(`TRIG ${SHOT_TRACK}`);
        await session.client.inputButton(stepKey, true);
        expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'a turn under a step key moves the live slot by the stock step').toBe(2);
        await session.client.inputButton(stepKey, false);
        expect(await smpOf(), 'the release leaves the live slot where the held turn put it').toBe(2);
        // a trigger leaves the slot where the turns put it: the next turn, taken after the trigger, steps from where the turns left it (2), so it moves the slot to 3
        await ui.tap(`TRIG ${SHOT_TRACK}`, { until: { state: smpOf, done: (n) => n === 2, what: 'the trigger leaves the stored slot where the turns put it' } });
        expect((await turns.turnUntilMoved(smpEnc, smpOf)).value, 'a turn after the trigger steps from the slot the turns left').toBe(3);
      },
      { initSounds: false },
    );
  });

  test('fine turn: the first page turns START in whole units; the wave page, zoomed in, in fine steps that move the marker by about a column', async () => {
    await withShot([SHOT_TRACK], async ({ rt }) => {
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT, whose first page is the SYN page'));
      const view = await sourceView(rt);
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
