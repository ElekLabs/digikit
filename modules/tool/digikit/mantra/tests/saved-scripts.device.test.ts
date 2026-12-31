import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pollUntil } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { hasTrig } from '@digi/regression/runtime/pattern-flags.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { compile } from '../../../../../packages/script-lang/src/index.ts';
import { answer, asking, ledIs, pageOf, placeTrigs, stepsOf, untilReleased, scriptOf } from './mantra-device.ts';

/**
 * A saved script on a device: a file of mantra's folder on the card is a generator.
 * The track plays the first trigs of the script's file. A new file plays from the next pass after
 * `LoadScripts`, and again after a restart. With no file the track is released, so all trigs play.
 * Host tests cover the reading, its errors and the list.
 */
const MANTRA = 'digikit/mantra';
const NAME = 'My steps';
const FILE = `data/digikit/mantra/${NAME}.script`;
const STEPS = 16;
const PLACED = 11;
const HITS = 3;
const WITHIN = { withinMs: 60_000, intervalMs: 20 } as const;
const SET_TRIG = 'cf.pattern.fn.set_trig';

/** A script that plays the first `hits` trigs, counted from the start or from the end. */
function script(step: string): Uint8Array {
  const compiled = compile(`param hits 0..length = 2;
fn generate(ctx: ctx) -> bools {
  let play = ctx.none();
  let n = 0;
  for i in 0..ctx.length {
    let s = ${step};
    if ctx.trigs[s] && n < hits { play[s] = true; n += 1; }
  }
  return play;
}
`);
  if (!compiled.ok) throw new Error(compiled.diagnostics[0]!.message);
  return compiled.bytes;
}

cardRigs('mantra: saved scripts', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SET_TRIG)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('a script of the card plays, a new file takes over, and with no file all trigs play', async () => {
    const file = join(mkdtempSync(join(tmpdir(), 'mantra-script-')), 'first.script');
    writeFileSync(file, script('i'));
    let rt: TestRuntime = await h.load('mantra-saved', { modules: [MANTRA, { name: FILE, file }], selection: [moduleStorePath(h.device, MANTRA)] });
    expect((await bootInfoLoaded(rt.session, h.plan, 1)).results.slice(0, 1), 'mantra loads').toEqual([0]);
    const { track, flags } = await placeTrigs(h, rt, PLACED, STEPS);
    const placed = (await flags()).flatMap((w, s) => (hasTrig(w) ? [s] : []));
    const firstTrigs = placed.slice(0, HITS);
    const lastTrigs = placed.slice(-HITS);

    const state = async () => answer(await asking(h, rt, (client) => client.getState({})));
    const readAfter = (revision: number) =>
      pollUntil(rt.clock, async () => (await state()).scriptsRevision, (now) => now !== revision, { ...WITHIN, message: 'the scripts are not read' });
    const playingNow = async () => {
      const driven = (await state()).driven.find((d) => d.track === track);
      return { pass: driven?.pass ?? 0, plays: driven ? stepsOf(driven.mask, STEPS) : [] };
    };
    const picked = (steps: number[], from = 0) =>
      pollUntil(rt.clock, playingNow, ({ pass, plays }) => pass >= from && plays.join() === steps.join(), { ...WITHIN, message: `the track does not play ${steps.join()} from pass ${from}` });
    const trackNow = async () => answer(await asking(h, rt, (client) => client.getTracks({ firstTrack: pageOf(track) }))).tracks.find((t) => t.track === track)!;

    await readAfter(0);
    const set = answer(await asking(h, rt, async (client) => client.setTrack({ track, on: true, generator: NAME, values: [HITS], script: await scriptOf(client, NAME), revision: (await trackNow()).revision })));
    expect(set, 'SetTrack takes the saved script').toMatchObject({ changed: false, track: { generator: NAME, values: [HITS] } });
    await picked(firstTrigs);

    const reload = async (change: () => Promise<void>) => {
      const before = (await state()).scriptsRevision;
      await change();
      await asking(h, rt, (client) => client.loadScripts({}));
      await readAfter(before);
    };
    await rt.ui.tap('PLAY', { until: ledIs(h, rt, 'PLAY', true) });
    const playing = await picked(firstTrigs, 1);
    await reload(() => h.usb(rt, async (dk) => {
      await dk.delete(FILE);
      await dk.put(FILE, script('ctx.length - 1 - i'));
    }));
    const replaced = await picked(lastTrigs, playing.pass + 1);
    await rt.ui.tap('STOP', { until: ledIs(h, rt, 'PLAY', false) });

    rt = await h.restart(rt);
    await readAfter(0);
    expect(await trackNow(), 'the stored setting finds its script').toMatchObject({ on: true, gone: false, generator: NAME, values: [HITS] });
    // the pattern was not saved, so the panel places the trigs again
    expect((await placeTrigs(h, rt, PLACED, STEPS)).track, 'the same free track').toBe(track);
    await picked(lastTrigs);

    await reload(() => h.usb(rt, (dk) => dk.delete(FILE)));
    await untilReleased(h, rt, track);
    const released = (await state()).driven.map((d) => d.track);
    const gone = await trackNow();
    record(h.artifacts, 'saved-scripts', { placed, playing, replaced, released, gone, bytes: readFileSync(file).length });
    expect(released, 'mantra releases the track').not.toContain(track);
    expect(gone, 'the setting stays').toMatchObject({ on: true, gone: true });
    await rt.session.expectNoFault('mantra saved scripts');
  });
});
