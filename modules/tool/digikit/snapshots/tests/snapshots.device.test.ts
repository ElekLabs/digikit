import fs from 'node:fs';
import path from 'node:path';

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
 * has none; FUNC + REC, STOP and PLAY and REMOVE reach the page. A pasted sound leaves the snapshot that is on; a reload does not. What the knobs, the lines and the refusals do are host tests, the model test and stories. What the firmware shows here: the knobs in the Sound of each
 * pattern's kit, that YES + TRIG reaches the module over the firmware's page and not over a question of the firmware, that a reload of a pattern keeps the way
 * back, and the empty page of a new project.
 */
const MODULE = 'digikit/snapshots';
const DEBUG = 'digikit/debug';
const ROW = 'Snapshots';
/** The stock CC of each device's filter frequency (its parameter row, finding 239), on channel 1 for track 1. */
const CC = { dt2: 74, dn2: 16, st: 74 } as const;
/** The filter frequency's place in the sound (finding 252). */
const PLACE = { dt2: 36, dn2: 67, st: 28 } as const;
const WITHIN = { withinMs: 20_000, intervalMs: 20 } as const;

/**
 * The stored filter frequency of a track (from 1). Read as two bytes: the sounds of the Digitone II's kits lie at odd addresses, where a read of a halfword by words is off by one.
 */
async function frequency(rt: TestRuntime, device: keyof typeof PLACE, track = 1): Promise<number> {
  const at = (await soundObjectAddress(rt, device, track)) + 0x14 + 2 * PLACE[device];
  const [high, low] = await emulatorRead(rt.session)(at, 2);
  return (high! << 8) | low!;
}

const until = <T>(state: () => Promise<T>, what: string, done: (now: T) => boolean) => ({ state, done, what, withinMs: WITHIN.withinMs });

/** The name of the sound of a track, at +4 of its record. */
async function soundName(rt: TestRuntime, device: keyof typeof PLACE, track: number): Promise<string> {
  return Buffer.from(await emulatorRead(rt.session)((await soundObjectAddress(rt, device, track)) + 4, 16)).toString('hex');
}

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
  const viewKey = async (key: string, what: string, held?: number) => {
    const before = stackKey(await rt.ui.stack());
    await rt.ui.tap(key, { until: { stack: (now) => stackKey(now) !== before, what }, ...(held === undefined ? {} : { held }) });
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
  return { knob, reads, turn, viewKey, pageKey, header, make, set, pattern, newPattern, openPage };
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


    test('a question of the firmware keeps YES, and a pattern that is reloaded keeps the way back', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots-content', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { knob, reads, turn, viewKey, make, set } = steps(run, rt);
      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);

      await set(1, 100);
      /* stock TEMP SAVE and, after a turn, the reload of the pattern: the knob gets back what was saved with the snapshot on */
      const hash = await rt.session.frameHash();
      await rt.ui.tap('YES', { held: rt.session.key('FUNC'), until: until(() => rt.session.frameHash(), 'the pattern is saved', (now) => now !== hash) });
      await turn(55);
      await rt.ui.tap('NO', { held: rt.session.key('FUNC'), until: reads(100, 'the pattern is reloaded') });
      // the same key still gives the user's own value
      await set(1, 40);
      // last, as the question may keep the TRIG's release from the firmware: the saved project asks before a save, and a YES held there holds no snapshot key
      const question = viewClassOf(run.device, 'confirm');
      await rt.ui.tap('SETTINGS', { held: 'FUNC', until: { view: 'confirm' } });
      await rt.ui.tap('TRIG 1', { held: rt.session.key('YES'), until: { stack: (now) => now[0]?.vptr === question, what: 'the question takes the keys' } });
      // the firmware takes the keys in order: with the question gone by NO, the TRIG before it has been handled
      await rt.ui.tap('NO', { until: { stack: (now) => now[0]?.vptr !== question, what: 'NO closes the question' } });
      expect(await knob(), 'no snapshot is set over a question').toBe(40 << 8);

      await rt.session.expectNoFault('snapshots');
    });

    test('FUNC + REC, STOP and PLAY reach the page, and PLAY and REMOVE give the knob back', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots-change', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { reads, turn, viewKey, pageKey, make, set, openPage } = steps(run, rt);
      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);

      /* a key with FUNC held that the firmware would take: the page's line or grid changes */
      const funcKey = async (key: string, what: string) => {
        const before = await rt.session.frameHash();
        await rt.ui.tap(key, { held: rt.session.key('FUNC'), until: until(() => rt.session.frameHash(), what, (now) => now !== before) });
      };
      /* NO leaves the page for the menu it came from; SETTINGS closes that */
      const leave = async () => {
        await viewKey('NO', 'the page closes');
        await viewKey('SETTINGS', 'the menu closes');
      };
      await openPage();
      await funcKey('RECORD', 'COPY');
      await pageKey('TRIG 2', 'the cursor on 2');
      await funcKey('STOP', 'PASTE');
      await leave();
      await set(2, 100);
      /* the page opens on the one that is on */
      await openPage();
      await funcKey('PLAY', 'CLEAR');
      await rt.ui.wait(reads(40, 'CLEAR puts the snapshot off'));
      await leave();

      await set(1, 100);
      await openPage();
      await pageKey('YES', 'the knobs of 1');
      await pageKey('RIGHT', 'the menu');
      await rt.ui.tap('YES', { until: reads(40, 'REMOVE gives the knob back') });
      await rt.session.expectNoFault('snapshots');
    });

    test('MORPH moves the knob from A to B by its page, and its off gives the user’s value back', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots-morph', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { knob, reads, turn, viewKey, pageKey, make, openPage } = steps(run, rt);
      /* DIGI_SNAPSHOTS_SHOTS=<dir> keeps the screens that the test stands on */
      const shot = async (name: string) => {
        const dir = process.env.DIGI_SNAPSHOTS_SHOTS;
        if (dir) fs.writeFileSync(path.join(dir, `${run.device}-${name}.png`), await rt.session.framePng());
      };
      /* a row of a menu: down to it, then YES */
      const row = async (down: number, what: string) => {
        await pageKey('RIGHT', 'the menu');
        for (let i = 0; i < down; i++) await pageKey('DOWN', `row ${i + 1}`);
        if (what === 'MORPH') await shot('menu');
        await pageKey('YES', what);
      };
      /* A is 100 and B is 20: the raw value at a position of 0 to 127 */
      const at = (position: number) => (100 << 8) - Math.round(((80 << 8) * position) / 127);
      /* The position of MORPH after each turn: a detent is a step, held at A and B. One event of an encoder carries at most 30 detents.
         The wait ends on the value of that position: the knob passes others on the way. */
      let position = 0;
      const turns = async (detents: number, what: string) => {
        position = Math.max(0, Math.min(127, position + detents));
        const value = at(position);
        await rt.ui.turn('ENC A', detents, { until: until(knob, what, (w) => w === value) });
      };
      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);
      await make(2, 20, 40);
      /* the Syntakt's analog tracks, 9 to 12: nothing of MORPH writes their sounds */
      const analog = async () => {
        if (run.device !== 'st') return [];
        const read = emulatorRead(rt.session);
        return Promise.all([9, 10, 11, 12].map(async (t) => [...(await read(await soundObjectAddress(rt, run.device, t), 0x100))]));
      };
      const untouched = await analog();

      await openPage();
      await row(1, 'SET A');
      await pageKey('TRIG 2', 'the cursor on 2');
      await row(2, 'SET B');
      await shot('a-and-b');
      await row(3, 'MORPH');
      await shot('morph-off');
      expect(await knob(), 'nothing is written before a turn').toBe(40 << 8);
      await turns(30, 'towards B');
      await turns(30, 'further');
      await turns(4, 'the middle');
      expect(await knob(), 'the middle').toBe(at(64));
      await shot('morph-mid');
      await turns(30, 'near B');
      await turns(30, 'nearer B');
      await turns(30, 'all of B');
      expect(await knob(), 'all of B').toBe(20 << 8);
      await shot('morph-b');
      for (let i = 0; i < 5; i++) await turns(-30, 'back towards A');
      expect(await knob(), 'all of A').toBe(100 << 8);
      await shot('morph-a');
      await rt.ui.tap('YES', { until: reads(40, 'MORPH off gives the user’s value back') });
      expect(await analog(), 'the sounds of the analog tracks').toEqual(untouched);

      await rt.session.expectNoFault('snapshots');
    });

    test('a pasted sound leaves the snapshot that is on, and a reload does not', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots-replaced', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const { turn, viewKey, pageKey, header, set, openPage } = steps(run, rt);
      const knobs = async () => [await frequency(rt, run.device, 1), await frequency(rt, run.device, 2)];
      const both = (one: number, two: number, what: string) => until(knobs, what, ([a, b]) => a === one << 8 && b === two << 8);
      /* track 2 has channel 2 */
      const turnTwo = async (one: number, two: number) => {
        await sendCc(rt, 2, CC[run.device], two);
        await rt.ui.wait(until(knobs, `the knob of track 2 is ${two}`, ([, b]) => b === two << 8));
        await turn(one);
      };
      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turnTwo(40, 70);

      /* snapshot 1 holds the same value on both tracks */
      await openPage();
      await pageKey('RIGHT', 'the menu');
      await viewKey('YES', 'the page closes');
      await header('snapshots-edit-turn', 13);
      await turnTwo(100, 100);
      await rt.ui.tap('YES', { until: both(40, 70, 'the kit’s own values are back') });
      await set(1, 100);
      await rt.ui.wait(both(100, 100, 'snapshot 1 is on'));

      /* TEMP SAVE and the reload of the pattern keep the way back of both tracks */
      const hash = await rt.session.frameHash();
      await rt.ui.tap('YES', { held: rt.session.key('FUNC'), until: until(() => rt.session.frameHash(), 'the pattern is saved', (now) => now !== hash) });
      await turnTwo(55, 55);
      await rt.ui.tap('NO', { held: rt.session.key('FUNC'), until: both(100, 100, 'the pattern is reloaded') });
      await set(1, 40);
      await rt.ui.wait(both(40, 70, 'off gives both own values back'));

      /* the sound of track 1, with the snapshot's value, is pasted to track 2 */
      await set(1, 100);
      await rt.ui.wait(both(100, 100, 'snapshot 1 is on again'));
      await viewKey('RECORD', 'the sound of track 1 is copied', rt.session.key('TRK'));
      const selected = await rt.session.frameHash();
      await rt.ui.tap('TRIG 2', { held: rt.session.key('TRK'), until: until(() => rt.session.frameHash(), 'track 2 is selected', (now) => now !== selected) });
      const first = await soundName(rt, run.device, 1);
      expect(await soundName(rt, run.device, 2), 'the two tracks start with different sounds').not.toBe(first);
      await rt.ui.tap('STOP', { held: rt.session.key('TRK'), until: until(() => soundName(rt, run.device, 2), 'the sound is pasted', (name) => name === first) });
      await set(1, 40);
      /* the module takes the keys in order: with the page up, the off is done */
      await openPage();
      expect(await knobs(), 'off leaves the pasted sound and gives track 1 its own value').toEqual([40 << 8, 100 << 8]);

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
