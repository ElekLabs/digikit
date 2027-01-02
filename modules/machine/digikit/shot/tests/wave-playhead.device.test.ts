import path from 'node:path';
import { deviceProfile, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { DEVICES } from '@digi/regression/runtime/devices.ts';
import { repoRoot, scheduledTurns, word } from '@digi/test-support';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { describe, expect, test } from 'vitest';
import { PAGE_KEY, SHOT_TRACK, openWavePage, waveRig } from './wave-page.ts';
import { expectLineOnlyForTheSlotPlayed, expectPlayhead, tapMode } from './wave-playhead.ts';
import { knobIndex, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { halfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { usesRealDspFor } from '@digi/test-support/device';

usesRealDspFor('the line follows the playhead word that the SHARC voice publishes');

// SHOT's wave page draws a line where the voice of its track is playing. The page asks for the position (DK_PAGE_PLAYHEAD); the machines service publishes the track while the page is on top
// and redraws it while the voice sounds; the voice runs on the SHARC. A real TRIG press plays the note, and the screen is the only place the firmware's view, the redraw and the DSP's published
// frame meet: before the note the plot is still, while it sounds a line shows and moves later, a second note sends it back to the newer note, and after the note ends it is gone. Then a step whose SMP
// is locked to the second pool entry plays that entry while the page shows the first: the line does not show until the page shows the entry the voice plays.
// Frames with the line are saved (4x PNG) to the folder named by DK_WAVE_FRAMES (default out/wave-frames).

for (const device of DEVICES)
  describe(`SHOT wave page playhead on the ${device}`, () => {
    const profile = deviceProfile(device);
    const handle = waveRig(device, 'SHOT wave playhead');

    test('a note draws a line that moves later, a newer note takes it back, and it is gone when the note ends', async () => {
      const rt = handle.runtime;
      const { session, ui } = rt;
      const { overlay, waveDrawn } = await openWavePage(rt, device);
      await expectPlayhead(session, {
        trig: (until) => ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        again: (until) => ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until }),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: `${device}-playhead`,
      });
      // SMP locked on a step to the second entry: the voice plays entry 1 while the page shows entry 0. A step lock is made on the page with SHOT's controls (the overlay): GRID RECORDING, a trig,
      // the step key held while SMP turns by one unit; the page key goes back to the wave page.
      const smpPosition = profile.adapter!.machine!.param_slots![0]!;
      const smpOf = async () => (await storedKnobWord(rt, device, SHOT_TRACK, smpPosition)) >> 8;
      const smpEnc = 'ENC D';
      const STEP = 4; // detents of one unit of the stock encoder (smp-turn.device.test.ts)
      const turns = scheduledTurns(session, rt.clock);
      const toOverlay = () => ui.tap(PAGE_KEY, { until: { state: () => grid(session), done: overlay, what: 'the page key shows the overlay page', withinMs: 10_000 } });
      const toWave = () => ui.tap(PAGE_KEY, { until: { state: () => grid(session), done: (s) => !overlay(s) && waveDrawn(s), what: 'the page key shows the wave page', withinMs: 10_000 } });
      expect(await smpOf(), 'the page shows entry 0').toBe(0);
      await toOverlay();
      // the stock filter swallows the first counts after rest (finding 201): turn SMP up and back so that the lock turn below comes through
      expect((await turns.turnUntilMoved(smpEnc, smpOf, STEP)).value, 'a turn moves SMP to entry 1').toBe(1);
      expect((await turns.turnUntilMoved(smpEnc, smpOf, -STEP)).value, 'a turn moves SMP back to entry 0').toBe(0);
      await tapMode(rt, 'RECORD');
      await ui.tap(`TRIG ${SHOT_TRACK}`, { holdMs: 40, until: { state: () => grid(session), done: overlay, what: 'the trig press leaves the overlay page', withinMs: 5000 } });
      const stepKey = session.key(`TRIG ${SHOT_TRACK}`);
      await session.client.inputButton(stepKey, true);
      // events one at a time get a turn through the stock encoder filter under the held key; each is read back, so the held key has taken the press before the next (a turn it has not taken yet would
      // move the base word, which stays at entry 0 under a lock; wave-fine-words.device.test.ts)
      for (let i = 0; i < 8; i++) {
        await turns.burst(smpEnc, 1, STEP);
        expect(await smpOf(), `event ${i} of the lock turn leaves the base SMP`).toBe(0);
      }
      await session.client.inputButton(stepKey, false);
      await tapMode(rt, 'RECORD');
      await toWave();
      // the lock the line is judged against: while the step plays, the SMP word that a voice slot of the DSP transmit frame receives changes from the base word (entry 0); without that the lock
      // was never made and a missing line would say nothing. Other slots hold their own words, so the proof is a slot whose word changes.
      const { fx } = profile as unknown as { fx: { lfo_frame: number; lfo_frame_stride: number; lfo_slots: number } };
      const smpIndex = knobIndex(device, smpPosition);
      const sentSmp = (slot: number) => halfword(session, fx.lfo_frame + fx.lfo_frame_stride * slot + 2 * (smpIndex - 25));
      // a DN2 note takes the next voice slot; a DT2 track has its own (track 3 is slot 2): every slot is read on both
      const slots = Array.from({ length: fx.lfo_slots }, (_, s) => s);
      const lockPlays = async () => {
        const first: number[] = [];
        const seen: string[] = [];
        await pollEmulated(
          session,
          async () => {
            const words = await Promise.all(slots.map(sentSmp));
            if (first.length === 0) first.push(...words);
            seen.push(words.map((w) => w.toString(16)).join(','));
            return words;
          },
          (words) => words.some((w, i) => w !== first[i]),
          { emulatedMs: 8000, intervalMs: 20, message: () => `no voice slot's SMP word changes while the locked step plays, so the step has no lock; last reads ${seen.slice(-4).join(' | ')}` },
        );
      };
      await expectLineOnlyForTheSlotPlayed(session, {
        play: async () => {
          await tapMode(rt, 'PLAY');
          await lockPlays();
        },
        shown: smpOf,
        show: async () => {
          await toOverlay();
          const now = await smpOf();
          expect(now === 1 ? now : (await turns.turnUntilMoved(smpEnc, smpOf, (1 - now) * STEP)).value, 'the page now shows entry 1').toBe(1);
          await toWave();
        },
        stop: () => tapMode(rt, 'PLAY'),
        frames: process.env.DK_WAVE_FRAMES ?? path.join(repoRoot(), 'out/wave-frames'),
        name: `${device}-lock`,
      });
      // the word the line follows is the stock firmware's again once the page is left (on the Digitakt II it is the stock sampler's preview position, finding 257):
      // two blocks after another track's page is drawn the DSP has cleared both records, and nothing was previewed here
      const record = await word(session, portAnchorAddress(device, device === 'dt2' ? '1.17' : '1.12', 'cf.link.site.reply_copy_lit'));
      await ui.tap('TRIG 1', { until: { state: () => word(session, record + 8), done: (w) => w === 0, what: 'the playhead word is stock\'s again', withinMs: 5000 } });
      await session.expectNoFault(`wave page playhead on the ${device}`);
    });
  });
