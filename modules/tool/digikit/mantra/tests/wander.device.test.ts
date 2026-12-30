import { pollUntil } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { hasTrig, isMuted } from '@digi/regression/runtime/pattern-flags.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { answer, asking, driveTrack, freezeFromPage, ledIs, placeTrigs, stepsOf } from './mantra-device.ts';

/**
 * The wander script on a device: it picks which programmed trigs play.
 * The test puts trigs on 11 steps and turns wander on with Hits 4 and Change 100.
 * `GetState` shows exactly 4 playing steps with trigs, stopped and playing.
 * A removed trig is no longer picked. Freeze mutes exactly the trigs that do not play.
 * Integration tests cover which 4 it picks, and Change, Loop and Variation.
 * Waits end on the flag words and the steps.
 */
const MANTRA = 'digikit/mantra';
const STEPS = 16;
const PLACED = 11;
const HITS = 4;
const CHANGE = 100;
/** A later pass: its steps are made during the pass before it. */
const LATER_PASS = 2;
const WITHIN = { withinMs: 60_000, intervalMs: 20 } as const;
const SET_TRIG = 'cf.pattern.fn.set_trig';

cardRigs('mantra: wander', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SET_TRIG)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('wander plays exactly Hits of the programmed trigs, follows a trig edit, and Freeze mutes the rested ones', async () => {
    const rt: TestRuntime = await h.load('mantra-wander', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    expect((await bootInfoLoaded(rt.session, h.plan, 1)).results.slice(0, 1), 'mantra loads').toEqual([0]);
    const { track, flags } = await placeTrigs(h, rt, PLACED, STEPS);
    const trigs = async () => (await flags()).flatMap((w, s) => (hasTrig(w) ? [s] : []));
    await driveTrack(h, rt, 'wander', [HITS, CHANGE], track);

    const heard = async () => {
      const state = answer(await asking(h, rt, (client) => client.getState({})));
      const driven = state.driven.find((d) => d.track === track);
      return { pass: driven?.pass ?? 0, plays: driven ? stepsOf(driven.mask, STEPS) : [] };
    };
    /**
     * The first `GetState` from pass `from` on with Hits of the trigs `among`, other than `unlike`.
     * Before the script ran, the steps are old, or all steps.
     */
    const picked = async (among: number[], from = 0, unlike: number[] = []) =>
      pollUntil(rt.clock, heard, ({ pass, plays }) => pass >= from && plays.length === HITS && plays.every((s) => among.includes(s)) && plays.join() !== unlike.join(), {
        ...WITHIN,
        message: `no mask with ${HITS} of the trigs ${among.join()} from pass ${from} other than ${unlike.join()}`,
      });

    const placed = await trigs();
    expect(placed, `trigs on the first ${PLACED} steps`).toEqual(Array.from({ length: PLACED }, (_, s) => s));
    const first = await picked(placed);
    const { tracks } = answer(await asking(h, rt, (client) => client.getTrigs({})));
    expect(stepsOf(tracks[track]!.steps, STEPS), 'GetTrigs has the trigs the panel placed').toEqual(placed);

    // remove a playing trig by its key: the steps follow while stopped
    const gone = first.plays[0]!;
    await rt.ui.tap('RECORD', { until: ledIs(h, rt, 'RECORD', true) });
    await rt.ui.tap(`TRIG ${gone + 1}`, { until: { state: async () => (await flags())[gone]!, done: (w: number) => !hasTrig(w), what: `step ${gone} holds no trig`, ...WITHIN } });
    await rt.ui.tap('RECORD', { until: ledIs(h, rt, 'RECORD', false) });
    const left = await trigs();
    expect(left).toEqual(placed.filter((s) => s !== gone));
    const edited = await picked(left);

    // a later pass picks from the same trigs
    await rt.ui.tap('PLAY', { until: ledIs(h, rt, 'PLAY', true) });
    const later = await picked(left, LATER_PASS);
    // the script goes on: a later pass picks other trigs
    const changed = await picked(left, later.pass + 1, later.plays);
    await rt.ui.tap('STOP', { until: ledIs(h, rt, 'PLAY', false) });

    // Freeze mutes the trigs that do not play in the pass 0 steps
    const stopped = await picked(left);
    const before = await flags();
    const rests = (s: number) => hasTrig(before[s]!) && !stopped.plays.includes(s);
    await freezeFromPage(rt, flags, (now) => now.every((w, s) => isMuted(w) === rests(s)));
    const frozen = await flags();
    record(h.artifacts, 'wander', { placed, first, gone, edited, later, changed, stopped, before, frozen });
    for (let s = 0; s < STEPS; s++) {
      expect(hasTrig(frozen[s]!), `step ${s} keeps its trig, or has none as before`).toBe(hasTrig(before[s]!));
      expect(isMuted(frozen[s]!), `step ${s}: muted exactly when it has a trig and wander rested it (plays ${stopped.plays.join()})`).toBe(rests(s));
    }
    await rt.session.expectNoFault('mantra wander');
  });
});
