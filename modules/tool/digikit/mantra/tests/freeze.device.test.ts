import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { hasTrig, isMuted } from '@digi/regression/runtime/pattern-flags.ts';
import { answer, asking, driveTrack, freezeFromPage, gravityVariant, pageOf, placeTrigs, untilReleased } from './mantra-device.ts';
import { generatorSteps } from './generator/generator-mask.ts';

/**
 * Freeze on a real firmware (docs/plans/sequencer-change.md 12.10).
 * The page's input callback calls `dk_sequencer_freeze_rests` as mantra.
 * The firmware setters then mute the trigs that do not play, and the page turns the track off.
 * The test puts trigs on 11 steps of a free sound track. The Syntakt's default pattern has trigs on
 * track 1. Gravity at density 4 plays steps 0, 4, 8 and 12 (`generatorSteps`).
 * The transport is stopped, so the Freeze uses the pass 0 steps.
 * The test reads the trig flag words (`isMuted`), `GetTracks` (off) and `GetState` (released).
 * Waits end on the flag words and the settings.
 */
const MANTRA = 'digikit/mantra';
const STEPS = 16;
/** The steps that get a trig: the first eleven keys, so that steps past 8 are checked too. */
const PLACED = 11;
const DENSITY = 4;
const SET_TRIG = 'cf.pattern.fn.set_trig';

cardRigs('mantra: Freeze', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SET_TRIG)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('FUNC with ON turned left on the page mutes the trigs that do not play, keeps the others, turns mantra off and releases the track', async () => {
    const rt = await h.load('mantra-freeze', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    expect((await bootInfoLoaded(rt.session, h.plan, 1)).results.slice(0, 1), 'mantra loads').toEqual([0]);
    const plays = generatorSteps('gravity', DENSITY, gravityVariant(), 0, STEPS);
    expect(plays.length, 'the mask of pass 0 rests steps and plays some (else the Freeze proves nothing)').toBeGreaterThan(0);
    expect(plays.length).toBeLessThan(STEPS);

    // trigs on the first steps of a free sound track, in a pattern of 16 steps
    const { track, flags } = await placeTrigs(h, rt, PLACED, STEPS);
    const placed = await flags();
    const rested = (s: number) => hasTrig(placed[s]!) && !plays.includes(s);
    expect(placed.some((_, s) => rested(s)) && plays.some((s) => hasTrig(placed[s]!)), 'the pattern has a trig that rests and one that plays').toBe(true);
    expect(placed.slice(0, PLACED).every(hasTrig) && !placed.some(isMuted), `trigs on the first ${PLACED} steps and none muted`).toBe(true);

    await driveTrack(h, rt, 'gravity', [DENSITY], track);
    // FUNC held, encoder A left on the page: the page freezes, then turns the track off
    const frozenAsExpected = (f: number[]) => f.every((w, s) => isMuted(w) === (hasTrig(placed[s]!) && !plays.includes(s)));
    await freezeFromPage(rt, flags, frozenAsExpected);
    const frozen = await flags();
    const off = answer(await asking(h, rt, (client) => client.getTracks({ firstTrack: pageOf(track) }))).tracks.find((t) => t.track === track)!;
    const state = await untilReleased(h, rt, track);
    record(h.artifacts, 'freeze', { plays, placed, frozen, on: off.on, driven: state.driven.map((d) => d.track) });

    for (let s = 0; s < STEPS; s++) {
      expect(hasTrig(frozen[s]!), `step ${s} keeps its trig, or has none as before`).toBe(hasTrig(placed[s]!));
      expect(isMuted(frozen[s]!), `step ${s}: muted exactly when it has a trig and the mask rests it (track ${track}, plays ${plays.join()}; flags ${frozen.map((w) => w.toString(16)).join(' ')})`).toBe(rested(s));
    }
    expect(
      plays.map((s) => frozen[s]),
      'the steps that play are untouched',
    ).toEqual(plays.map((s) => placed[s]));
    expect(off.on, 'mantra is off for the track').toBe(false);
    expect(state.driven.some((d) => d.track === track), 'the track is released').toBe(false);
    await rt.session.expectNoFault('mantra Freeze');
  });
});
