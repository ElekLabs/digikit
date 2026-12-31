import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { compareToGolden, mismatchesOf, readBoxes, readGolden } from '@digi/regression/runtime/golden-screen.ts';
import { soundObjectAddress } from '@digi/regression/runtime/machine-list.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { createProject, loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import { pollUntil, viewClassOf } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { expect, test } from 'vitest';

/**
 * Snapshots on the device: EDIT from the page makes two snapshots, YES + TRIG sets and puts off each in its own pattern, also after a project save and load, and a new project
 * has none. What the knobs, the lines and the refusals do are host tests, the model test and stories. What the firmware shows here: the knobs in the Sound of each
 * pattern's kit, that YES + TRIG reaches the module over the firmware's page and not over a question of the firmware, that the reload of a pattern is seen as new
 * content, and the empty page of a new project.
 */
const MODULE = 'digikit/snapshots';
const DEBUG = 'digikit/debug';
const ROW = 'Snapshots';
/** The stock CC of each device's filter frequency (its parameter row, finding 239), on channel 1 for track 1. */
const CC = { dt2: 74, dn2: 16, st: 74 } as const;
/** CCs of other knobs of the filter and its envelope on each device; which of them a sound has differs, and the test needs any three. */
const OTHER_CCS = { dt2: [70, 71, 72, 73, 75, 77], dn2: [17, 18, 19, 20, 21, 22, 23], st: [70, 71, 72, 73, 75, 77] } as const;
/** The filter frequency's place in the sound (finding 252). */
const PLACE = { dt2: 36, dn2: 67, st: 28 } as const;
const WITHIN = { withinMs: 20_000, intervalMs: 20 } as const;

/**
 * The stored filter frequency of track 1. Read as two bytes: the sounds of the Digitone II's kits lie at odd addresses, where a read of a halfword by words is off by one.
 */
async function frequency(rt: TestRuntime, device: keyof typeof PLACE): Promise<number> {
  const at = (await soundObjectAddress(rt, device, 1)) + 0x14 + 2 * PLACE[device];
  const [high, low] = await emulatorRead(rt.session)(at, 2);
  return (high! << 8) | low!;
}

const until = <T>(state: () => Promise<T>, what: string, done: (now: T) => boolean) => ({ state, done, what, withinMs: WITHIN.withinMs });

/** The steps of a run: the filter frequency of track 1 and the module's keys. */
function steps(run: CardRig, rt: TestRuntime) {
  const knob = () => frequency(rt, run.device);
  const reads = (value: number, what: string) => until(knob, what, (w) => w === value << 8);
  /** The knob as a controller sets it: in EDIT the module takes it as turned. */
  const turn = async (value: number) => {
    await sendCc(rt, 1, CC[run.device], value);
    await rt.ui.wait(reads(value, `the knob is ${value}`));
  };
  /** A key that opens or closes a view. */
  const viewKey = async (key: string, what: string) => {
    const before = stackKey(await rt.ui.stack());
    await rt.ui.tap(key, { until: { stack: (now) => stackKey(now) !== before, what } });
  };
  /** The first `w` columns of the title rows are those of a story. */
  const header = (name: string, w: number) => {
    const golden = readGolden(run.device, name);
    const rows = { x: 0, y: 0, w, h: 9 };
    return pollUntil(
      rt.clock,
      async () => mismatchesOf(compareToGolden(golden, await rt.session.frameBytes(), rows, [])),
      (problems) => problems.length === 0,
      { ...WITHIN, message: () => `the line of ${name}` },
    );
  };
  /** A key that changes what the page shows. */
  const pageKey = async (key: string, what: string) => {
    const before = await rt.session.frameHash();
    await rt.ui.tap(key, { until: until(() => rt.session.frameHash(), what, (now) => now !== before) });
  };
  const openPage = async () => {
    await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
    await viewKey('YES', 'the page');
  };
  /** EDIT of snapshot `slot` (empty) from the page, the knob turned to `value`, YES: the kit's own `own` comes back. */
  const make = async (slot: number, value: number, own: number) => {
    await openPage();
    if (slot > 1) await pageKey(`TRIG ${slot}`, `the cursor on ${slot}`);
    await pageKey('RIGHT', 'the menu');
    await viewKey('YES', 'the page closes');
    /* the icon of the line: EDIT is up over the firmware's page (the words are the story's, with its own number) */
    await header('snapshots-edit-turn', 13);
    await turn(value);
    await rt.ui.tap('YES', { until: reads(own, 'the kit’s own value is back') });
  };
  const set = (slot: number, value: number) =>
    rt.ui.tap(`TRIG ${slot}`, { held: rt.session.key('YES'), until: reads(value, `snapshot ${slot}: ${value}`) });
  /** Another pattern, stopped: its kit is the live one at once. `value`: what its knob holds. */
  const pattern = async (n: 1 | 2, value: number) => {
    await viewKey('PTN', 'the pattern keys');
    await rt.ui.tap(`TRIG ${n}`, { until: reads(value, `pattern ${n}`) });
  };
  /** The first visit of a pattern: its kit's own value differs between devices, so the wait is for another one than now. */
  const newPattern = async (n: 2) => {
    const before = await knob();
    await viewKey('PTN', 'the pattern keys');
    await rt.ui.tap(`TRIG ${n}`, { until: until(knob, `pattern ${n}`, (w) => w !== before) });
  };
  return { knob, reads, turn, viewKey, make, set, pattern, newPattern, openPage };
}

cardRigs(
  'snapshots of knobs',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    test('YES + TRIG sets and puts off a snapshot in each pattern, also after save and load, and a new project has none', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { reads, turn, viewKey, make, set, pattern, newPattern, openPage } = steps(run, rt);

      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);
      await set(1, 100);
      await newPattern(2);
      await turn(70);
      await make(2, 20, 70);
      await set(2, 20);
      await pattern(1, 100);
      await set(1, 40);
      await pattern(2, 20);
      await set(2, 70);

      await set(2, 20);
      await pattern(1, 40);
      await set(1, 100);
      await savePanelProject(rt);
      await loadPanelProject(rt);
      await rt.ui.wait(reads(100, 'pattern 1 as saved'));
      await set(1, 40);
      await pattern(2, 20);
      await set(2, 70);

      await createProject(rt);
      await openPage();
      const empty = readGolden(run.device, 'snapshots-page-none');
      const boxes = readBoxes(run.device, 'snapshots-page-none').map((box) => [box]);
      const whole = { x: 0, y: 0, w: empty.width, h: empty.height };
      await pollUntil(
        rt.clock,
        async () => mismatchesOf(compareToGolden(empty, await rt.session.frameBytes(), whole, boxes)),
        (problems) => problems.length === 0,
        { ...WITHIN, message: () => 'the page of a new project has no snapshot' },
      );
      await rt.session.expectNoFault('snapshots');
    });


    test('a question of the firmware keeps YES, and a pattern that is reloaded ends the way back', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots-content', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { knob, reads, turn, viewKey, make, set } = steps(run, rt);
      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);

      await set(1, 100);
      /* stock TEMP SAVE and, after more turns, the reload of the pattern: four or more knobs of the track get their saved values back */
      const hash = await rt.session.frameHash();
      await rt.ui.tap('YES', { held: rt.session.key('FUNC'), until: until(() => rt.session.frameHash(), 'the pattern is saved', (now) => now !== hash) });
      await turn(55);
      const words = async () => {
        const bytes = await emulatorRead(rt.session)((await soundObjectAddress(rt, run.device, 1)) + 0x14, 2 * 101);
        return Array.from({ length: 101 }, (_, i) => (bytes[2 * i]! << 8) | bytes[2 * i + 1]!);
      };
      const before = await words();
      for (const cc of OTHER_CCS[run.device]) await sendCc(rt, 1, cc, 33);
      await rt.ui.wait(until(async () => (await words()).filter((w, i) => w !== before[i]).length, 'three more knobs are turned', (n) => n >= 3));
      await rt.ui.tap('NO', { held: rt.session.key('FUNC'), until: reads(100, 'the pattern is reloaded') });
      await turn(55);
      // with the way back gone the key puts the snapshot on; with it, the key would put it off and leave 55
      await set(1, 100);
      // last, as the question may keep the TRIG's release from the firmware: the saved project asks before a save, and a YES held there holds no snapshot key
      const question = viewClassOf(run.device, 'confirm');
      await rt.ui.tap('SETTINGS', { held: 'FUNC', until: { view: 'confirm' } });
      await rt.ui.tap('TRIG 1', { held: rt.session.key('YES'), until: { stack: (now) => now[0]?.vptr === question, what: 'the question takes the keys' } });
      // the firmware takes the keys in order: with the question gone by NO, the TRIG before it has been handled
      await rt.ui.tap('NO', { until: { stack: (now) => now[0]?.vptr !== question, what: 'NO closes the question' } });
      expect(await knob(), 'no snapshot is set over a question').toBe(100 << 8);

      await rt.session.expectNoFault('snapshots');
    });

    test('a TRIG with YES held starts no note, and a plain TRIG does', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots-note', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { turn, viewKey, make, set } = steps(run, rt);
      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);

      const pc = portAnchorAddress(run.device, FIRMWARE[run.device], 'cf.sequencer.fn.panel_note');
      await rt.session.client.pcProbeSet({ probes: [{ pc, label: 'note' }] });
      const notes = async () => (await rt.session.client.pcProbeReport()).probes[0]!.count;
      await rt.ui.tap('TRIG 2', { until: until(notes, 'a plain TRIG starts a note', (n) => n === 1) });
      await set(1, 100);
      await set(1, 40);
      expect(await notes(), 'YES + TRIG starts no note').toBe(1);
      await rt.session.expectNoFault('snapshots');
    });
  },
);
