import { createServiceClient, type ServiceClient } from '@digi/module-ui';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { compareToGolden, mismatchesOf, readBoxes, readGolden } from '@digi/regression/runtime/golden-screen.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { soundWord } from '@digi/regression/runtime/machine-list.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { deviceQueryChannel } from '@digi/workbench-core/module-ui/device-queries.ts';
import { expect, test } from 'vitest';
import { Mappings, Stage, State, type LearnReply, type Mapping } from '../workbench/gen/midi_mappings_pb.js';

/**
 * MIDI Mappings on the device: DIGIKIT > MIDI Mappings, LEARN from its menu, a press of a knob and a control change make a mapping, the control change then sets the
 * knob, and FUNC + NO deletes the mapping. What each screen shows and what each key of the list does are stories and host tests; the queries are host and page tests.
 * What the firmware shows here: LEARN from the menu is back on the parameter page with the header over it, the service still finds that page below the header and takes
 * the press of a knob (the view stack), the list has the mapping and the knob is set in the sound. The module's own queries are the readback of LEARN and of the list.
 */
const MODULE = 'digikit/midi-mappings';
const DEBUG = 'digikit/debug';
const ROW = 'MIDI Mappings';
/** A CC number that the firmware gives no meaning. */
const CC = 20;
/** The knob that the test presses: encoder E of the FILTER page, the filter frequency of each device: its place in the sound. */
const KNOB = { key: 'ENCODER E push', place: { dt2: 36, dn2: 67, st: 28 } } as const;
const WITHIN = { withinMs: 20_000, intervalMs: 20 } as const;

const asking = <T>(h: CardRig, rt: TestRuntime, use: (client: ServiceClient<typeof Mappings>) => Promise<T>): Promise<T> =>
  h.usb(rt, async (dk) => {
    const loaded = (await dk.modules()).find((m) => m.name.includes('midi-mappings') && m.uiInstance !== undefined);
    if (!loaded) throw new Error('MIDI Mappings is not loaded with a Workbench instance');
    const endpoint = dk.moduleQueries(loaded.index, loaded.uiInstance!, () => true);
    return use(createServiceClient(deviceQueryChannel(async () => endpoint), Mappings));
  });

function answer<T>(out: { ok: true; value: T } | { ok: false; error: unknown }): T {
  if (!out.ok) throw new Error(`a mapping query failed: ${JSON.stringify(out.error)}`);
  return out.value;
}

const learnOf = (h: CardRig, rt: TestRuntime) => async (): Promise<LearnReply> => answer(await asking(h, rt, (client) => client.learn({})));
const listOf = (h: CardRig, rt: TestRuntime) => async (): Promise<Mapping[]> => answer(await asking(h, rt, (client) => client.list({ first: 0 }))).mappings;

/** A wait for a state that the module or the service answers. */
const until = <T>(state: () => Promise<T>, what: string, done: (now: T) => boolean) => ({ state, done, what, withinMs: WITHIN.withinMs });

/** A key that opens or closes a view. */
const viewKey = async (rt: TestRuntime, key: string, what: string): Promise<void> => {
  const before = stackKey(await rt.ui.stack());
  await rt.ui.tap(key, { until: { stack: (now) => stackKey(now) !== before, what } });
};

/** A key that changes what a view of the module shows: its menu is a panel of the view, not a view of its own. */
const panelKey = async (rt: TestRuntime, key: string, what: string): Promise<void> => {
  const before = await rt.session.frameHash();
  await rt.ui.tap(key, { until: until(() => rt.session.frameHash(), what, (now) => now !== before) });
};

cardRigs(
  'LEARN maps a knob to a control',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    test('LEARN from the menu: a pressed knob and a control change make a mapping that sets the knob, and FUNC + NO deletes it', async () => {
      const modules = [DEBUG, MODULE];
      const rt: TestRuntime = await run.load('midi-mappings', { modules, selection: modules.map((m) => moduleStorePath(run.device, m)), stableBlocks: 300 });
      expect((await bootInfo(rt.session, run.plan)).results.slice(0, modules.length), 'the modules load').toEqual([0, 0]);
      const place = KNOB.place[run.device];
      const knob = () => soundWord(rt, run.device, 1, place);

      await viewKey(rt, 'FLTR', 'the FILTER page');
      await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
      await viewKey(rt, 'YES', 'the list');
      await panelKey(rt, 'RIGHT', 'the menu');
      await rt.ui.tap('YES', { until: until(learnOf(run, rt), 'LEARN waits for a knob', (l) => l.stage === Stage.KNOB) });

      // the header is over the FILTER page: the press of a knob reaches the service, which finds that page below the header
      await rt.ui.tap(KNOB.key, { until: until(learnOf(run, rt), 'LEARN took the knob', (l) => l.stage === Stage.CONTROL) });
      expect((await learnOf(run, rt)()).refusal, 'the knob can be mapped').toBe(0);
      await sendCc(rt, 1, CC, 0);
      await rt.ui.wait(until(learnOf(run, rt), 'the control made a mapping', (l) => l.saved && l.number === CC));
      await rt.ui.wait(until(listOf(run, rt), 'the list has the mapping', (m) => m.length === 1 && m[0]!.state === State.WORKS));
      expect((await listOf(run, rt)())[0], 'the mapping of the pressed knob').toMatchObject({
        name: 'FILTER FREQ',
        // a control change on channel 1 and a stock knob of track 1
        record: { source: 0x10, number: CC, target: 0x20, from: 0, to: 127 },
      });

      // the knob starts at its top, so the bottom first
      await sendCc(rt, 1, CC, 0);
      await rt.ui.wait(until(knob, 'the CC sets the knob to the bottom', (w) => w === 0));
      await sendCc(rt, 1, CC, 127);
      await rt.ui.wait(until(knob, 'the CC sets the knob to the top', (w) => w === 127 << 8));

      // a tap of NO ends LEARN; the list shows the row, and FUNC + NO deletes it
      await rt.ui.tap('NO', { until: until(learnOf(run, rt), 'LEARN is off', (l) => l.stage === Stage.OFF) });
      await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
      await viewKey(rt, 'YES', 'the list');
      await rt.ui.tap('NO', { held: rt.session.key('FUNC'), until: until(listOf(run, rt), 'the mapping is deleted', (m) => m.length === 0) });
      const empty = readGolden(run.device, 'mappings-list-empty');
      const boxes = readBoxes(run.device, 'mappings-list-empty').map((box) => [box]);
      const whole = { x: 0, y: 0, w: empty.width, h: empty.height };
      await pollUntil(
        rt.clock,
        async () => mismatchesOf(compareToGolden(empty, await rt.session.frameBytes(), whole, boxes)),
        (problems) => problems.length === 0,
        { ...WITHIN, message: () => 'the screen of the empty list' },
      );
      await rt.session.expectNoFault('MIDI mappings');
    });
  },
);
