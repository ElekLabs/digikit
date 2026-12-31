import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { compareToGolden, mismatchesOf, readBoxes, readGolden } from '@digi/regression/runtime/golden-screen.ts';
import { soundWord } from '@digi/regression/runtime/machine-list.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { createProject, loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { test } from 'vitest';

/**
 * Snapshots on the device: EDIT from the page makes two snapshots, YES + TRIG sets and puts off each in its own pattern, also after a project save and load, and a new project
 * has none. What the knobs, the lines and the refusals do are host tests and stories. What the firmware shows here: the knobs in the Sound of each pattern's kit, that
 * YES + TRIG reaches the module over the firmware's page, and the empty page of a new project.
 */
const MODULE = 'digikit/snapshots';
const DEBUG = 'digikit/debug';
const ROW = 'Snapshots';
/** The stock CC of the filter frequency, on channel 1 for track 1. */
const CC = 74;
/** The filter frequency's place in the sound (finding 252). */
const PLACE = { dt2: 36, dn2: 67, st: 28 } as const;
const WITHIN = { withinMs: 20_000, intervalMs: 20 } as const;

const until = <T>(state: () => Promise<T>, what: string, done: (now: T) => boolean) => ({ state, done, what, withinMs: WITHIN.withinMs });

cardRigs(
  'snapshots of knobs',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    test('YES + TRIG sets and puts off a snapshot in each pattern, also after save and load, and a new project has none', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('snapshots', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      const knob = () => soundWord(rt, run.device, 1, PLACE[run.device]);
      const reads = (value: number, what: string) => until(knob, what, (w) => w === value << 8);
      /** The knob as a controller sets it: in EDIT the module takes it as turned. */
      const turn = async (value: number) => {
        await sendCc(rt, 1, CC, value);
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
        await rt.ui.tap('PTN', { until: { ms: 500, why: 'the pattern keys light' } });
        await rt.ui.tap(`TRIG ${n}`, { until: reads(value, `pattern ${n}`) });
      };

      await savePanelProject(rt);
      await viewKey('FLTR', 'the FILTER page');
      await turn(40);
      await make(1, 100, 40);
      await set(1, 100);
      await pattern(2, 127);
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
  },
);
