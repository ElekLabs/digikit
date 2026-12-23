import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { panelLedIndex, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { hasTrig, isMuted, patternFlags } from '@digi/regression/runtime/pattern-flags.ts';
import { setPatternLength } from '@digi/regression/runtime/sequencer-song.ts';
import { topChanged } from '@digi/regression/runtime/ui.ts';
import { answer, asking, driveTrack, gravityVariant, pageOf, untilReleased } from './mantra-device.ts';
import { generatorSteps } from './generator-mask.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the page's input callback calling the sequencer service as mantra, and the firmware's own mute setter reaching the pattern the tick reads for the trigs the mask rests; the decision (FUNC with ON turned left) and the mask rule are host tests of the page model and of the service",
  devices: ['dt2', 'dn2', 'st'],
  dsp: 'zero',
  modules: ['core/services/shortcuts', 'core/services/sequencer'],
});

/**
 * What only the firmware shows of mantra's Freeze (docs/plans/sequencer-change.md 12.10): the page's input callback, which runs as mantra, may call the sequencer service's `dk_sequencer_freeze_rests`, whose firmware setters
 * then mute the trigs that the track's mask rests in the pattern the tick reads, and the page turns the track off first. The selected track gets trigs on its first 8 steps by the panel (the Syntakt's default pattern holds some of its own); gravity at density 4 plays steps 0, 4, 8 and 12 of 16 (the generator's own
 * mask, `generatorSteps`, as the rested-steps test reads it). The transport is stopped, so the mask the Freeze goes by is the one published for pass 0, which the next start plays. The page is opened with TRK + PAGE,
 * FUNC is held and encoder A turned left. Read back from the guest: the flag words of the 16 steps (a muted trig is the firmware's own, `isMuted`), the settings (`GetTracks`: mantra is off) and the sequencer's
 * owner (`GetState` lists no driven track: the track was released). Waits end on the flag words themselves and on the settings.
 */
const MANTRA = 'digikit/mantra';
const STEPS = 16;
/** The steps given a trig by the panel: the first eleven keys, so that steps past 8 are checked against the mask (the Syntakt's first press of TRIG 12 places none: docs/findings/213 section 8 [O]; its default pattern holds trigs of its own, which stay). */
const PLACED = 11;
/** The tracks searched for the one the panel's trig lands in. */
const TRACKS = 12;
const DENSITY = 4;
const WITHIN = { withinMs: 60_000, intervalMs: 20 } as const;
const OFF = 0x01;
const SET_TRIG = 'cf.pattern.fn.set_trig';

cardRigs('mantra: Freeze', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SET_TRIG)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('FUNC with ON turned left on the page mutes the trigs the mask rests, keeps those that play, turns mantra off and releases the track', async () => {
    const rt = await h.load('mantra-freeze', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    expect((await bootInfoLoaded(rt.session, h.plan, 1)).results.slice(0, 1), 'mantra loads').toEqual([0]);
    const plays = generatorSteps('gravity', DENSITY, gravityVariant(), 0, STEPS);
    expect(plays.length, 'the mask of pass 0 rests steps and plays some (else the Freeze proves nothing)').toBeGreaterThan(0);
    expect(plays.length).toBeLessThan(STEPS);

    // the grid: a trig on each of the 16 steps of track 1, in a pattern 16 steps long; each tap ends when the key's LED shows it
    const ledValue = async (name: string): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * panelLedIndex(h.device, name), 2 * panelLedIndex(h.device, name) + 2), 16);
    const lit = (name: string, on: boolean) => ({ state: () => ledValue(name), done: (v: number) => (v !== OFF) === on, what: `${name} ${on ? 'lit' : 'dark'}` });
    await setPatternLength(rt, h.device, STEPS);
    await rt.ui.tap('RECORD', { until: lit('RECORD', true) });
    // the panel's trig lands in the selected track, which is not track 1 on every device (the Syntakt's is another): the track is the one whose step 0 changed
    const first = async (): Promise<boolean[]> => {
      const all: boolean[] = [];
      for (let t = 0; t < TRACKS; t++) all.push(hasTrig((await patternFlags(rt, h.device, t, undefined, 1))[0]!));
      return all;
    };
    const before = await first();
    let track = -1;
    await rt.ui.tap('TRIG 1', { until: { state: async () => (await first()).findIndex((on, t) => on !== before[t]), done: (t) => (track = t) >= 0, what: 'a trig toggled by the panel on one track', ...WITHIN } });
    const flags = () => patternFlags(rt, h.device, track, undefined, STEPS);
    // a device's default pattern can hold trigs of its own (the Syntakt's), and a key press on one clears it: only the steps without a trig are pressed, each waiting on its flag word
    for (let s = 1; s <= PLACED; s++) {
      if (!hasTrig((await flags())[s - 1]!)) await rt.ui.tap(`TRIG ${s}`, { until: { state: async () => (await flags())[s - 1]!, done: hasTrig, what: `step ${s - 1} holds a trig`, ...WITHIN } });
    }
    await rt.ui.tap('RECORD', { until: lit('RECORD', false) });
    const placed = await flags();
    const rested = (s: number) => hasTrig(placed[s]!) && !plays.includes(s);
    expect(placed.some((_, s) => rested(s)) && plays.some((s) => hasTrig(placed[s]!)), 'the pattern has a trig that rests and one that plays').toBe(true);
    expect(placed.slice(0, PLACED).every(hasTrig) && !placed.some(isMuted), `trigs on the first ${PLACED} steps and none muted`).toBe(true);

    await driveTrack(h, rt, DENSITY, track);
    // the page of the selected track, opened by the action's keys
    await rt.ui.tap('PAGE', { held: 'TRK', until: { stack: topChanged, what: 'the mantra page opened' } });

    // FUNC held, encoder A left: the page's input callback freezes, then turns the track off
    // the inputs reach the firmware in the order they are sent, so FUNC is down for the turn; the wait is on the turn's result
    await rt.session.client.inputButton(rt.session.key('FUNC'), true);
    // the setters run one step at a time in the UI task, so the wait ends on the whole pattern: exactly the rested steps muted
    const frozenAsExpected = (f: number[]) => f.every((w, s) => isMuted(w) === (hasTrig(placed[s]!) && !plays.includes(s)));
    await rt.ui.turn('ENC A', -1, { until: { state: flags, done: frozenAsExpected, what: 'the rested trigs muted by the Freeze', ...WITHIN } });
    await rt.session.client.inputButton(rt.session.key('FUNC'), false);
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
