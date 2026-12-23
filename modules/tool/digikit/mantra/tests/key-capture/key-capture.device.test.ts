import { pollUntil, readViewStack, viewStackFacts, word as guestWord } from '@digi/test-support';
import { oledPixel } from '@digi/workbench-core/oled-frame.ts';
import { createServiceClient, type ServiceClient } from '@digi/module-ui';
import { deviceQueryChannel } from '@digi/workbench-core/module-ui/device-queries.ts';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { Mantra } from '../../workbench/gen/mantra_pb.js';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'patch_sets.emulator', contains: 'core/input' },
  modules: ['digikit/mantra', 'digikit/debug', 'core/services/shortcuts', 'core/services/sequencer'],
  sources: ['sdk/decl/imports/ui.toml'],
});

/**
 * What only the firmware shows of the key capture of core/input: the stock `TrackSelectionView` is pushed by the TRK press and leaves on the TRK release, so the release must reach it
 * although a module page (mantra's, opened by [TRK]+[PAGE]) is the top view by then. Hold TRK, tap PAGE, release TRK inside the page, tap NO, tap PLAY (the stock "clear TRK preset" dialog
 * is TRK held + PLAY): the stack is what it was before the script, no dialog opened, and the capture table is empty. The page opens on every device (each device's TRK key id comes from its device file). Waits are on view-stack changes, never wall time. The capture rules are unit tests (`runtime/platform/input/keys/src/key_walk/tests.rs`, `runtime/platform/ui/host/tests/views.rs`).
 */
const MANTRA = 'digikit/mantra';
const DEBUG = 'digikit/debug';
const INFO = 'input_keys_info';
// the words of `input_keys_info` (src/rs/src/keys_info.rs): version, the capture table and its length, the counters and their number
const W_VERSION = 1;
const W_CAPTURE = 9;
const W_CAPTURE_LEN = 10;
const W_COUNTERS = 11;
const W_COUNTERS_LEN = 12;
// the counters (`Counters`, runtime/platform/input/keys/src/counters.rs)
const KC_MASKED = 0;
const KC_RANGE = 1;
const KC_ORPHAN = 2;
const KC_CLAIMED_SUBSCRIBER = 4;
const KC_STALE = 6;
const DRAINED = { drained: true } as const;
// the pattern page test: the pattern's length, the project settings (project + 0x30), their value record (settings + 0x10) and its page word (+0x18), and the row of steps of page_view.c (x 22 + 26g + 6i, y 46)
const LENGTH = 24;
const SETTINGS = 0x30;
const RECORD = 0x10;
const PAGE_WORD = 0x18;
const STEPS_X = 22;
const STEPS_Y = 46;
const GROUP_PITCH = 26;
const STEP_PITCH = 6;
const WITHIN = { withinMs: 10_000, intervalMs: 100 } as const;

cardRigs('key capture: a key held under a module page is released to the stock view that took its press', { devices: devicesOf(() => true), dsp: 'zero', symbols: [...CARD_SYMBOLS, INFO], initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('hold TRK, tap PAGE, release TRK in the page, tap NO, tap PLAY: the stack is as before and the capture table is empty', async () => {
    const rt = await h.load('key-capture', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const read = emulatorRead(rt.session);
    const stack = async () => (await readViewStack(read, facts)).map((v) => v.view);
    const same = (want: number[]) => (got: number[]) => got.length === want.length && got.every((v, i) => v === want[i]);

    const word = async (at: number) => Buffer.from(await read(at, 4)).readUInt32BE(0);
    const info = planSymbol(h.plan, INFO);
    expect(await word(info + 4 * W_VERSION), 'input_keys_info has the capture words (version 2)').toBeGreaterThanOrEqual(2);

    const before = await stack();
    expect(before.length, 'the main screen is on the stack').toBeGreaterThan(0);

    await rt.ui.hold('TRK', true, { stack: (now) => now.length > before.length, withinMs: 10_000, what: 'TRK pushed a view on the stack' });
    const held = await stack();
    await rt.ui.tap('PAGE', {
      until: { stack: (now) => now.length === held.length + 1 && now[0]!.view !== held[0], withinMs: 10_000, what: 'the mantra page opened on the TRK + PAGE chord' },
    });
    // the page opens above the held TRK's view: a new view on top, on every device (the shortcut is declared for hold TRK, press PAGE)
    const open = await stack();
    await rt.ui.hold('TRK', false, { stack: (now) => now.length === before.length + 1, withinMs: 10_000, what: 'the TRK release reached the stock view that took its press' });
    // the TRK release reaches the stock view that took the press: it leaves, whatever is on top; the page stays
    const released = await stack();
    expect(released[0], 'the page is still the top view').toBe(open[0]);
    expect(released.slice(1), 'under the page the stack is as before the script').toEqual(before);
    // NO acts once the module has seen every key up: the capture table (the words the module keeps for held keys) is empty
    const keysDown = async () => {
      const table = Buffer.from(await read(await word(info + 4 * W_CAPTURE), 4 * (await word(info + 4 * W_CAPTURE_LEN))));
      return Array.from({ length: table.length / 4 }, (_, i) => table.readUInt32BE(i * 4)).filter((w) => w !== 0).length;
    };
    await rt.ui.wait({ state: keysDown, done: (n: number) => n === 0, what: 'every key is up in the capture table', withinMs: 10_000 });
    await rt.ui.tap('NO', { until: { stack: (now) => same(before)(now.map((v) => v.view)), withinMs: 10_000, what: 'NO closed the page' } });
    await rt.ui.tap('PLAY', { until: DRAINED });
    expect(await stack(), 'PLAY opened no dialog: no key is held for the firmware').toEqual(before);

    const table = Buffer.from(await read(await word(info + 4 * W_CAPTURE), 4 * (await word(info + 4 * W_CAPTURE_LEN))));
    expect(
      Array.from({ length: table.length / 4 }, (_, i) => table.readUInt32BE(i * 4)).filter((w) => w !== 0),
      'every key is up: the capture table is empty',
    ).toEqual([]);
    const counters = Buffer.from(await read(await word(info + 4 * W_COUNTERS), 4 * (await word(info + 4 * W_COUNTERS_LEN))));
    const count = (i: number) => counters.readUInt32BE(4 * i);
    expect(count(KC_MASKED), 'no event reached the hook under a masked interrupt level').toBe(0);
    expect(count(KC_RANGE), 'every key index of the script is in the table').toBe(0);
    expect(count(KC_CLAIMED_SUBSCRIBER), 'the shortcuts service claimed the PAGE press').toBeGreaterThanOrEqual(1);
    expect(count(KC_ORPHAN), 'no receiver went away with its key down: the page closed after every key was up').toBe(0);
    expect(count(KC_STALE), 'no entry was left behind by a skipped release').toBe(0);
    await rt.session.expectNoFault('key capture');
  });

  /**
   * What only the firmware shows of the knob page: an encoder turn reaches the page the module opened (the view pool hands it `input` events), the track the page edits is the one the firmware has selected (`dk_selected_track`),
   * and the write is the module's own setting, which the Workbench's query reads back. Open the page with TRK + PAGE, turn knob C one detent (the first parameter of the first generator: density; A is ON and B the generator), wait on the track's setting changing, close with NO. The cells, the
   * writes and the keys are host tests (`page.hostc.test.ts`).
   */
  test('a turn of knob C on the open page writes the density of the selected track', async () => {
    const rt = await h.load('knob-page', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const read = emulatorRead(rt.session);
    const stack = async () => (await readViewStack(read, facts)).map((v) => v.view);
    // the density of every track: the page edits the track the firmware has selected, which is not the same index on every device
    const densities = async (): Promise<number[]> => {
      const all: number[] = [];
      for (let first = 0, more = true; more; ) {
        const out = await asking(rt, (client) => client.getTracks({ firstTrack: first }));
        if (!out.ok) throw new Error(`GetTracks failed: ${JSON.stringify(out.error)}`);
        for (const t of out.value.tracks) all[t.track] = t.values[0]!;
        first = out.value.next;
        more = first !== 0;
      }
      return all;
    };
    const asking = <T>(runtime: TestRuntime, use: (mantra: ServiceClient<typeof Mantra>) => Promise<T>): Promise<T> =>
      h.usb(runtime, async (dk) => {
        const loaded = (await dk.modules()).find((m) => m.name.includes('mantra') && m.uiInstance !== undefined);
        if (!loaded) throw new Error('mantra is not loaded with a Workbench instance');
        const endpoint = dk.moduleQueries(loaded.index, loaded.uiInstance!, () => true);
        return use(createServiceClient(deviceQueryChannel(async () => endpoint), Mantra));
      });

    const before = await stack();
    const start = await densities();
    const onTop = (length: number) => ({ stack: (now: { view: number }[]) => now.length === length, what: `the view stack to hold ${length} views` });
    await rt.ui.hold('TRK', true, { stack: (now) => now.length > before.length, what: 'TRK to push its view' });
    const held = await stack();
    await rt.ui.tap('PAGE', { until: { stack: (now) => now.length === held.length + 1 && now[0]!.view !== held[0], what: 'the mantra page to open on TRK + PAGE' } });
    await rt.ui.hold('TRK', false, onTop(before.length + 1));
    const rose = (now: number[]) => now.some((v, track) => v === start[track]! + 1);
    await rt.ui.turn('ENC C', 1, { until: { state: densities, done: rose, what: 'the density of one track to rise by one after a turn of knob C' } });
    const now = await densities();
    expect(
      now.flatMap((v, track) => (v === start[track] ? [] : [track])),
      'exactly one track changed: the selected one',
    ).toHaveLength(1);
    await rt.ui.tap('NO', { until: onTop(before.length) });
    await rt.session.expectNoFault('knob page');
  });
  /**
   * What only the firmware shows of the pattern page (finding 212): the page of 16 steps the trig keys show is one value of the project settings that the stock PAGE key changes in grid recording, and the knob page's row of steps follows it. The pattern is made 24
   * steps long (a length word of the live pattern, written the way sequencer-length.device.test.ts does), so a second page of 8 steps exists. With RECORD on and the knob page open, a tap on PAGE (the page returns 0 for it, so it reaches the firmware) moves the
   * firmware's page to 1 and the drawn row to the 8 steps of that page; a second tap wraps to page 0 and 16 boxes (on Syntakt, whose track has eight pages, it reaches page 2). The page is read from guest memory (the project singleton, its settings, the settings' value record, the word at +0x18), the row from the frame.
   * Waits are on those two states and on the LED frame changing after RECORD. The row, the keys and the stopped and playing states are host tests (`page.hostc.test.ts`).
   */
  test('PAGE under the knob page moves the pattern page of the trig keys and the drawn row follows it', async () => {
    const rt = await h.load('knob-page-steps', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const decl = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    const byte = async (at: number) => ((await guestWord(rt.session, at - (at % 4))) >>> ((3 - (at % 4)) * 8)) & 0xff;
    const pattern = await guestWord(rt.session, decl('cf.sequencer.value.pattern_ptr'));
    const mode = await byte(pattern + decl('cf.sequencer.value.pattern_mode_offset'));
    // with the pattern's mode on (Syntakt) a track has its own length word and the selected track (12) is short: the test selects track 2 (TRK + TRIG 2), which has several pages, and leaves the lengths as they are
    const own = mode !== 0;
    if (!own) await rpc(rt.session, 'mem.cf.write', { addr: pattern + decl('cf.sequencer.value.pattern_length_offset'), hex: LENGTH.toString(16).padStart(4, '0') });
    if (own) {
      await rt.ui.hold('TRK', true, DRAINED);
      await rt.ui.tap('TRIG 2', { until: DRAINED });
      await rt.ui.hold('TRK', false, DRAINED);
    }
    const secondPage = own ? 16 : LENGTH - 16;

    // the project's settings value record: project pointer, settings at +0x30, the record at settings + 0x10, the page word at record + 0x18
    const pageOf = async () => guestWord(rt.session, (await guestWord(rt.session, (await guestWord(rt.session, decl('cf.project.value.project_ptr'))) + SETTINGS + RECORD)) + PAGE_WORD);
    // the boxes of the knob page's row of steps (layout of page_view.c): the top-left pixel of each of the 16 is lit when the step is drawn
    const boxes = async () => {
      const got = await rt.session.client.framebufferGet({ data: true });
      const frame = new Uint8Array(Buffer.from(got.data_b64!, 'base64'));
      let drawn = 0;
      for (let at = 0; at < 16; at++) if (oledPixel(frame, STEPS_X + GROUP_PITCH * Math.floor(at / 4) + STEP_PITCH * (at % 4), STEPS_Y)) drawn++;
      return drawn;
    };
    const rowAndPage = async () => ({ page: await pageOf(), boxes: await boxes() });
    const stack = async () => (await readViewStack(emulatorRead(rt.session), facts)).map((v) => v.view);

    const before = await stack();
    const initialLeds = (await rt.session.leds()).leds;
    await rt.ui.tap('RECORD', { until: { state: async () => (await rt.session.leds()).leds, done: (leds) => leds !== initialLeds, what: 'the LED frame to change after RECORD' } });
    await rt.ui.hold('TRK', true, { stack: (now) => now.length > before.length, what: 'TRK to push its view' });
    const held = await stack();
    await rt.ui.tap('PAGE', { until: { stack: (now) => now.length === held.length + 1 && now[0]!.view !== held[0], what: 'the mantra page to open on TRK + PAGE' } });
    await rt.ui.hold('TRK', false, { stack: (now) => now.length === before.length + 1, what: 'the TRK view to leave under the page' });
    await pollUntil(rt.clock, rowAndPage, (now) => now.page === 0 && now.boxes === 16, { ...WITHIN, message: 'the page to start on page 0 with 16 boxes' });

    await rt.ui.tap('PAGE', { until: { state: rowAndPage, done: (now) => now.page === 1 && now.boxes === secondPage, what: `the firmware's page to be 1 and the row ${secondPage} boxes after PAGE` } });
    await rt.ui.tap('PAGE', { until: { state: rowAndPage, done: (now) => now.page === (own ? 2 : 0) && now.boxes === 16, what: own ? 'the second PAGE to reach page 2 and 16 boxes' : 'the second PAGE to wrap to page 0 and 16 boxes' } });
    await rt.ui.tap('NO', { until: { stack: (now) => now.length === before.length, what: 'NO to close the page' } });
    await rt.session.expectNoFault('knob page steps');
  });
  /**
   * What only the firmware shows of the ON cell: the page's input callback runs as the UI module, so the page only writes the setting and the module's own tick claims the track (a claim made in the callback is refused by the sequencer service with
   * DK_E_CONTEXT and logged as "mantra claim refused"). Open the page, turn knob A (ON) one detent right, wait on the track being driven (the Workbench's GetState lists it) and read the debug log: no claim was refused. The log is read through the debug module,
   * since a warning is not kept in the runtime's small ring.
   */
  test('knob A switches the track on: the track is driven and no claim is refused', async () => {
    const rt = await h.load('knob-page-on', { modules: [MANTRA, DEBUG], selection: [moduleStorePath(h.device, MANTRA), moduleStorePath(h.device, DEBUG)] });
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const stack = async () => (await readViewStack(emulatorRead(rt.session), facts)).map((v) => v.view);
    const driven = async (): Promise<number[]> =>
      h.usb(rt, async (dk) => {
        const loaded = (await dk.modules()).find((m) => m.name.includes('mantra') && m.uiInstance !== undefined);
        if (!loaded) throw new Error('mantra is not loaded with a Workbench instance');
        const mantra = createServiceClient(deviceQueryChannel(async () => dk.moduleQueries(loaded.index, loaded.uiInstance!, () => true)), Mantra);
        const out = await mantra.getState({});
        if (!out.ok) throw new Error(`GetState failed: ${JSON.stringify(out.error)}`);
        return out.value.driven.map((d) => d.track);
      });
    const before = await stack();
    await rt.ui.hold('TRK', true, { stack: (now) => now.length > before.length, what: 'TRK to push its view' });
    const held = await stack();
    await rt.ui.tap('PAGE', { until: { stack: (now) => now.length === held.length + 1 && now[0]!.view !== held[0], what: 'the mantra page to open on TRK + PAGE' } });
    await rt.ui.hold('TRK', false, { stack: (now) => now.length === before.length + 1, what: 'the TRK view to leave under the page' });
    expect(await driven(), 'no track is driven before the turn').toEqual([]);
    await rt.ui.turn('ENC A', 1, { until: { state: driven, done: (now) => now.length === 1, what: 'the track to be driven after a turn of knob A' } });
    const log = await h.usb(rt, (dk) => dk.readLog());
    const text = (words: number[]) => String.fromCharCode(...words.flatMap((w) => [w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff]).filter((b) => b > 0));
    expect(log.filter((e) => text(e.args.slice(0, 4)).startsWith('mantra claim')), 'the tick claimed the track: nothing was refused').toEqual([]);
    await rt.session.expectNoFault('knob page on');
  });
});
