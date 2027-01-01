import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import type { ModuleFileClient } from '@digi/module-ui';
import { bindModuleFiles } from '@digi/workbench-core/module-ui/module-files.ts';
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
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { compile } from '../../../../../packages/script-lang/src/index.ts';
import { readScriptNamed } from '../workbench/declared.ts';
import { ScriptLibrary, type DeviceScripts } from '../workbench/script-editor/script-library.ts';
import { answer, asking, ledIs, pageOf, placeTrigs, stepsOf, untilReleased } from './mantra-device.ts';

/**
 * A saved script on a device: a file of mantra's folder on the card is a generator.
 * The track plays the first trigs of the script's file. A new file plays from the next pass after
 * `LoadScripts`, and again after a restart. With no file the track is released, so all trigs play.
 * The Workbench page's library writes the new file and deletes it, over the device's own card and queries.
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

/** The page's library on the paused device: its files and queries move the emulator, so its own waits take no time. */
function pageLibrary(h: CardRig, rt: () => TestRuntime) {
  const onCard = <T>(use: (card: ModuleFileClient) => Promise<T>) =>
    h.usb(rt(), (dk) => use(bindModuleFiles(MANTRA, { session: async () => dk, check: () => {} }, () => true)));
  const files: ModuleFileClient = {
    list: () => onCard((card) => card.list()),
    read: (name) => onCard((card) => card.read(name)),
    send: (name, bytes, progress) => onCard((card) => card.send(name, bytes, progress)),
    remove: (name) => onCard((card) => card.remove(name)),
  };
  let tells: boolean | undefined;
  const state = async () => answer(await asking(h, rt(), (client) => client.getState({})));
  const device: DeviceScripts = {
    tellsReading: () => tells,
    reload: () => asking(h, rt(), (client) => client.loadScripts({})),
    readingEnd: async () => {
      const end = await pollUntil(rt().clock, async () => (await state()).scriptsReading, (now) => now !== 1, { ...WITHIN, message: 'the card reading does not end' });
      return end === 3 ? 'failed' : 'complete';
    },
    script: (name) => asking(h, rt(), (client) => readScriptNamed(client, (run) => run(), name)),
  };
  /** The page knows from its state poll whether the mantra says how a reading ends. */
  const look = async () => void (tells = (await state()).scriptsReading !== 0);
  const clock = { now: () => 0, after: () => () => {} };
  return { library: new ScriptLibrary({ files, device, clock }), look };
}

const textOf = (step: string) => `param hits 0..length = 2;
fn generate(ctx: ctx) -> bools {
  let play = ctx.none();
  let n = 0;
  for i in 0..ctx.length {
    let s = ${step};
    if ctx.trigs[s] && n < hits { play[s] = true; n += 1; }
  }
  return play;
}
`;

/** A script that plays the first `hits` trigs, counted from the start or from the end. */
function script(step: string): Uint8Array {
  const compiled = compile(textOf(step));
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
    const set = answer(await asking(h, rt, async (client) => client.setTrack({ track, on: true, generator: NAME, values: [{ name: 'hits', value: HITS }], revision: (await trackNow()).revision })));
    expect(set, 'SetTrack takes the saved script').toMatchObject({ changed: false, track: { generator: NAME, values: [HITS] } });
    await picked(firstTrigs);

    const { library, look } = pageLibrary(h, () => rt);
    await look();
    await library.refresh();
    await rt.ui.tap('PLAY', { until: ledIs(h, rt, 'PLAY', true) });
    const playing = await picked(firstTrigs, 1);
    const last = 'ctx.length - 1 - i';
    expect(await library.save(NAME, textOf(last)), 'the page saves over the file that plays').toEqual({ name: NAME, played: true });
    const replaced = await picked(lastTrigs, playing.pass + 1);
    await rt.ui.tap('STOP', { until: ledIs(h, rt, 'PLAY', false) });

    rt = await h.restart(rt);
    await readAfter(0);
    expect(await trackNow(), 'the stored setting finds its script').toMatchObject({ on: true, gone: false, generator: NAME, values: [HITS] });
    // the pattern was not saved, so the panel places the trigs again
    expect((await placeTrigs(h, rt, PLACED, STEPS)).track, 'the same free track').toBe(track);
    await picked(lastTrigs);

    await look();
    await library.refresh();
    expect(await library.delete(NAME), 'the page deletes the script').toBe(true);
    expect(library.error()).toBeUndefined();
    await untilReleased(h, rt, track);
    const released = (await state()).driven.map((d) => d.track);
    const gone = await trackNow();
    record(h.artifacts, 'saved-scripts', { placed, playing, replaced, released, gone, bytes: readFileSync(file).length });
    expect(released, 'mantra releases the track').not.toContain(track);
    expect(gone, 'the setting stays').toMatchObject({ on: true, gone: true });
    await rt.session.expectNoFault('mantra saved scripts');
  });
});
