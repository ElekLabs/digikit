import { RANGES } from '@digi/dk-session/gen_proto';
import { litPixels, word, emulatorSetHas, readTopMenuItems, readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { REDRAW } from '@digi/regression/runtime/panel-waits.ts';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { patchkit } from '@digi/regression/runtime/patchkit.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'patch_sets.emulator', contains: 'core/ui' },
  modules: ['digikit/debug', 'test/ui-views'],
  sources: ['sdk/decl/imports/ui.toml'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its debug service (log and panel hooks the test uses); its own behaviour is not asserted here',
    },
  ],
});

/**
 * What only the firmware shows of the module screens of core/ui (docs/plans/track-manager.md, "core/ui"). The fixture `test/ui-views` is a content module: in `init` it adds two
 * SETTINGS rows (`dk_ui_settings_row`); the first opens a full-screen view (frame and text; YES opens the stock text input, NO closes), the second an overlay.
 * Everything else is a unit test: the pool, the row registry and the canvas mapping (`runtime/platform/ui/host/tests`), the observer list and the owner id of a context
 * (`core/runtime` `spans_tests.rs`, `cleanup_tests.rs`).
 *
 * The screen is read from firmware state, never from pixels: the view stack (Brain, view manager, list of nodes, the View of each node and its vptr: the `[ui]` facts of the device
 * files, `viewStackFacts`) and the item list of the stock SETTINGS menu (the Menu object's item vector; the offsets are the structs of `ports/fw/menu.toml`).
 * - the rows are in SETTINGS after the stock rows (two more items while the module is loaded), and YES on a row runs its function;
 * - the full-screen view is a new top view of the stack (its vptr is not the one below), draws on every frame and gets the keys; YES opens the stock NameView (another top view);
 *   YES on it calls `done` with the text, NO calls nothing; NO closes the view and `closed` runs;
 * - the overlay is a new top view and goes away on the module's request;
 * - the view takes keys AND encoder turns through one `input` callback of the desc: the firmware's key and encoder offers reach it as `dk_input_event`s (the contract of
 *   `runtime/platform/ui/src/module_views.c`: the copied EncoderHandler vtable at View + 4 and the EncoderEvent offsets; `docs/findings/71-ui-components-1-17.md` "Encoder input of a module view");
 * - an unload with the view open takes it off the stack (the stack is what it was before the view) and removes the rows (the item count is what it was before the module), without a fault;
 * - the stock list is built again after a row is added or removed after its first build, without a project change: after the unload the open SETTINGS list and a list opened later have the stock rows only,
 *   and after the reload the rows are back (core/ui `ui_rows_pass`; the rule itself is a host test).
 */
const REPORT = 0x0f;
/** The elements of a menu's item vector are `shared_ptr<MenuItem>`: two words (core/ui `rows_of`). */

const MAX_STACK = 32;
/** `DK_KEY_UP` of `sdk/include/dk/shared/keys.h`: the logical key the input event carries, the same on every device. */
const DK_KEY_UP = 11;
/** `DK_KEY_LEFT`: the key the fixture uses and does nothing with, so that its repeats and release come to the view. */
const DK_KEY_LEFT = 13;
/** `DK_KEY_FUNC` of `sdk/include/dk/shared/keys.h`. */
const DK_KEY_FUNC = 17;
/** `DK_INPUT_FLAG_*` of `sdk/include/dk/platform/input_event.h`: the firmware's own bits of a key event. */
const FLAG = { down: 1, func: 2, double: 4, repeat: 8, tap: 16, hold: 32 } as const;
/** `DK_INPUT_ENCODER_LEVEL`. */
const ENCODER_LEVEL = 8;

type Report = {
  row1: number;
  row2: number;
  fullOpen: number;
  overlayOpen: number;
  drawsFull: number;
  drawsOverlay: number;
  closedFull: number;
  closedOverlay: number;
  doneCalls: number;
  /** The presses the view used (YES, NO); other keys pass on and show only in lastKey. */
  keyPresses: number;
  doneText: string;
  /** The input callback of the full-screen view: encoder turns, and the last key event (press or release). */
  encoderEvents: number;
  encoder: { control: number; delta: number; coarse: number; flags: number };
  lastKey: { control: number; flags: number };
  /** The last 8 key events of the view, oldest first (0 where there are fewer). */
  keyLog: { control: number; flags: number }[];
  keyEvents: number;
  /** The selected track from 0 (the module reads it on every UI pass). */
  selectedTrack: number;
};

const tapOf = (rt: TestRuntime) => (key: string, why = REDRAW) => rt.ui.tap(key, { until: { ms: 300, why } });

async function report(rt: TestRuntime): Promise<Report> {
  const reply = await rt.dk.request(REPORT);
  expect(reply.status, 'the module registered its command in init').toBe(0);
  const b = Buffer.from(reply.body);
  expect(b.length, 'report length').toBe(124);
  return {
    row1: b.readInt32BE(0),
    row2: b.readInt32BE(4),
    fullOpen: b.readUInt32BE(8),
    overlayOpen: b.readUInt32BE(12),
    drawsFull: b.readUInt32BE(16),
    drawsOverlay: b.readUInt32BE(20),
    closedFull: b.readUInt32BE(24),
    closedOverlay: b.readUInt32BE(28),
    doneCalls: b.readUInt32BE(32),
    keyPresses: b.readUInt32BE(36),
    doneText: b.subarray(40, 56).toString('latin1').replace(/\0+$/, ''),
    encoderEvents: b.readUInt32BE(56),
    encoder: { control: b.readUInt32BE(60), delta: b.readInt32BE(64), coarse: b.readUInt32BE(68), flags: b.readUInt32BE(120) },
    lastKey: { control: b.readUInt32BE(72), flags: b.readUInt32BE(76) },
    keyLog: Array.from({ length: 8 }, (_, i) => b.readUInt32BE(88 + 4 * i)).map((w) => ({ control: w >>> 8, flags: w & 0xff })),
    keyEvents: b.readUInt32BE(80),
    selectedTrack: b.readInt32BE(84),
  };
}

const until = (rt: TestRuntime, done: (r: Report) => boolean, message: string) =>
  pollEmulated(rt.session, () => report(rt), done, { emulatedMs: 20_000, message });

/** The firmware's view stack and SETTINGS menu, read from guest memory. */
function firmware(rt: TestRuntime) {
  const device = rt.session.options.device;
  const facts = viewStackFacts(device);
  if (!facts) throw new Error(`${device} has no [ui] facts`);
  const read = emulatorRead(rt.session);
  /** The vtable pointers of the stack, the top one first. */
  const vptrs = async () => (await readViewStack(read, facts, MAX_STACK)).map((v) => v.vptr);
  /** How many items the top view's menu has (the top view must be a menu: SETTINGS). */
  const topMenuItems = () => readTopMenuItems(read, facts);
  return { vptrs, topMenuItems };
}

/** Open SETTINGS and press YES on row `row` (counted from the top) of a menu with `rows` rows. */
async function pressSettingsRow(rt: TestRuntime, row: number, rows: number): Promise<void> {
  const tap = tapOf(rt);
  await tap('SETTINGS');
  // the menu keeps its cursor from the last time and stops at its ends (it does not wrap): UP over every row puts the cursor on the first
  for (let i = 0; i < rows; i++) await tap('UP');
  for (let i = 0; i < row; i++) await tap('DOWN');
  await tap('YES');
}

/** Back out of every screen to the main screen. */
async function leave(rt: TestRuntime): Promise<void> {
  const tap = tapOf(rt);
  for (let i = 0; i < 4; i++) await tap('NO');
}

async function expectUiViews(rt: TestRuntime): Promise<void> {
  const { session, dk } = rt;
  const device = session.options.device;
  const fw = firmware(rt);
  await expectRuntimeReady(session, patchkit);
  const tap = tapOf(rt);
  // the events core/ui logs when a module view is pushed and when it leaves the stack, and for the naming screen: what the test waits on (the firmware's view stack is read only to compare identities)
  // the fixture goes in with the debug module (the log commands exist only while it is loaded) in one selection and one restart: a second restart would count a second
  // unstable boot, and the boot after it would be a safe-mode boot (the harness allows one controlled install restart)
  await installWithDebug(rt, 'test/ui-views');
  const events = await rt.listen();
  const opened = (flags: number) => events.until('VIEW_OPENED', (e) => (e.args[1]! | 0) === flags, { withinMs: 10_000 });
  const viewClosed = () => events.until('VIEW_CLOSED', undefined, { withinMs: 10_000 });
  const inputOpened = () => events.until('TEXT_INPUT_OPENED', undefined, { withinMs: 10_000 });
  const sameStack = (want: number[], message: string) =>
    pollEmulated(session, () => fw.vptrs(), (v) => v.length === want.length && v.every((x, i) => x === want[i]), { emulatedMs: 10_000, message });
  // the main screen is up when the view stack has a view; SETTINGS is open when the top view changed
  await pollEmulated(session, () => fw.vptrs(), (v) => v.length > 0, { emulatedMs: 20_000, message: 'the main screen is not on the view stack' });
  const stockRows = async () => {
    const below = await fw.vptrs();
    await tap('SETTINGS');
    await pollEmulated(session, () => fw.vptrs(), (v) => v.length > below.length, { emulatedMs: 10_000, message: 'SETTINGS did not open' });
    const n = await fw.topMenuItems();
    await leave(rt);
    return n;
  };
  const mainStack = await fw.vptrs();
  // the stack the stock firmware has after FLTR on the main screen: the reference for the end of the test, where the page key of our page has selected the same stock parameter page ([ui.views] of the device file names no class for it)
  await tap('FLTR');
  const filterStack = await pollEmulated(session, () => fw.vptrs(), (v) => v.length === mainStack.length, { emulatedMs: 10_000, message: 'FLTR on the main screen changed the depth of the stack' });
  expect(RANGES.ui_views_test, 'reserved command range of the fixture').toEqual([0x0f, 0x0f]);
  const first = await report(rt);
  expect([first.row1, first.row2], 'dk_ui_settings_row in init: both rows added').toEqual([0, 0]);
  expect([first.fullOpen, first.overlayOpen]).toEqual([0, 0]);

  // The rows: two more items in the SETTINGS menu, at its end.
  const rowsWith = await stockRows();
  // the stock rows are the rest: there is one restart only, so the menu is never measured without the module, and the firmware keeps the rows of an unloaded module until it rebuilds the list
  const rowsBefore = rowsWith - 2;
  const row1 = rowsBefore;

  // The full-screen view: a new top view above the SETTINGS menu.
  await pressSettingsRow(rt, row1, rowsWith);
  await opened(0);
  const open = await until(rt, (r) => r.drawsFull > 0, 'the view was never drawn');
  expect(open.fullOpen, 'dk_ui_view_open returned a view').toBe(1);
  const withView = await fw.vptrs();
  expect(withView[0], 'the top view is not the SETTINGS menu below it').not.toBe(withView[1]);
  const grown = await until(rt, (r) => r.drawsFull > open.drawsFull, 'the view is drawn on every frame, not once');
  expect(grown.drawsFull).toBeGreaterThan(open.drawsFull);
  // the canvas `glyph` call reaches the screen: the fixture's 9 x 9 box outline (32 lit pixels) is at x 100, y 4 of the full-screen view, and its inside is dark
  const screen = await session.frameBytes();
  expect([litPixels(screen, 100, 109, 4, 13), litPixels(screen, 101, 108, 5, 12)], 'the view\'s glyph is on screen').toEqual([32, 0]);

  // The input contract: a turn of an encoder is a DK_INPUT_ENCODER event (encoder 0 = A, signed detents, coarse 0), and the key is the logical key with its press and its release.
  // A turn goes to the view first: the stock screen below does not take it (the callback counts it).
  const turned = async (enc: string, detents: number, want: number, message: string) => {
    await rt.ui.turn(enc, detents, { until: { drained: true } });
    return until(rt, (r) => r.encoderEvents === want, message);
  };
  const a = await turned('ENC A', 1, 1, 'the view got no turn of ENC A');
  expect(a.encoder, 'a turn of A: control 0, one detent, not coarse').toEqual({ control: 0, delta: 1, coarse: 0, flags: 0 });
  const e = await turned('ENC E', -3, 2, 'the view got no turn of ENC E');
  expect(e.encoder, 'a turn of E: control 4, three detents down').toEqual({ control: 4, delta: -3, coarse: 0, flags: 0 });
  // the encoder pushed in while it turns is the coarse turn
  const push = rt.session.key('PUSH C');
  await rt.session.client.inputButton(push, true);
  const coarse = await turned('ENC C', 2, 3, 'the view got no coarse turn');
  await rt.session.client.inputButton(push, false);
  expect(coarse.encoder, 'a turn of C with C pushed in: control 2, coarse').toEqual({ control: 2, delta: 2, coarse: 1, flags: 0 });
  // the level encoder is control 8, and its turn carries no flag bit
  const level = await turned('LEVEL', 1, 4, 'the view got no turn of the level encoder');
  expect(level.encoder, 'a turn of the level encoder: control 8, one detent, not coarse').toEqual({ control: ENCODER_LEVEL, delta: 1, coarse: 0, flags: 0 });
  // FUNC held while encoder A turns: the turn still reaches the view (no stock view takes it), and its flags have FUNC (the firmware's encoder event has none: core/ui asks core/input whether FUNC is down)
  const funcButton = rt.session.key('FUNC');
  await rt.session.client.inputButton(funcButton, true);
  const funcTurn = await turned('ENC A', 1, 5, 'the view got no turn of ENC A with FUNC held');
  await rt.session.client.inputButton(funcButton, false);
  expect(funcTurn.encoder, 'FUNC + a turn of A: control 0, the FUNC bit').toEqual({ control: 0, delta: 1, coarse: 0, flags: FLAG.func });
  // a key that the view does not use (UP) reaches the callback as a press, told which key; the release belongs to whoever took the press (core/input), so the view hears none
  const keysBefore = (await report(rt)).keyEvents;
  await tap('UP');
  const up = await until(rt, (r) => r.keyEvents >= keysBefore + 1, 'the view got no press of UP');
  expect(up.keyEvents, 'an unused press is not followed by a release for the view').toBe(keysBefore + 1);
  expect(up.lastKey, 'the last key event is the press of UP').toEqual({ control: DK_KEY_UP, flags: FLAG.down });
  expect(up.fullOpen, 'an unused key does not close the view').toBe(1);

  // The firmware's flag bits reach the view unchanged. LEFT is a key the view uses (the fixture does nothing with it), so that its repeats and release come to the view.
  const events_of = (r: Report, control: number) => r.keyLog.filter((k) => k.control === control).map((k) => k.flags);
  const leftBefore = (await report(rt)).keyEvents;
  await tap('LEFT');
  const plain = await until(rt, (r) => r.keyEvents >= leftBefore + 2, 'the view got no press and release of LEFT');
  expect(events_of(plain, DK_KEY_LEFT).slice(-2), 'a plain tap: the press, then the release with the tap bit').toEqual([FLAG.down, FLAG.tap]);
  // FUNC held: the press has FUNC, and the release has FUNC (from the memory of the press) and tap
  const funcBefore = (await report(rt)).keyEvents;
  await rt.ui.tap('LEFT', { until: { drained: true }, held: 'FUNC' });
  const withFunc = await until(rt, (r) => events_of(r, DK_KEY_LEFT).length >= 2 && r.keyEvents >= funcBefore + 3, 'the view got no FUNC + LEFT');
  expect(events_of(withFunc, DK_KEY_LEFT).slice(-2), 'FUNC + a tap').toEqual([FLAG.down | FLAG.func, FLAG.func | FLAG.tap]);
  expect(events_of(withFunc, DK_KEY_FUNC).slice(-1), 'the FUNC press itself is a plain press').toEqual([FLAG.down]);
  // a held key: repeats (the first at 200 ms, then every 67 ms), the hold bit on the sixth, and the release is still the tap of the last pressed key
  const left = rt.session.key('LEFT');
  await rt.session.client.inputButton(left, true);
  const held = await until(rt, (r) => events_of(r, DK_KEY_LEFT).some((f) => (f & FLAG.hold) !== 0), 'a held LEFT never got the hold bit');
  await rt.session.client.inputButton(left, false);
  const released = await until(rt, (r) => (events_of(r, DK_KEY_LEFT).at(-1)! & FLAG.down) === 0 && r.keyEvents > held.keyEvents, 'the release of the held LEFT did not come');
  const heldFlags = events_of(released, DK_KEY_LEFT);
  // the press may also carry the double bit (the same key was pressed less than 267 ms of emulated time before), and the repeats repeat the press flags: test the bits, not the whole word
  expect(heldFlags.at(-1)! & (FLAG.tap | FLAG.down), `the release of a held key has the tap bit and not the down bit (flags ${heldFlags.join(',')})`).toBe(FLAG.tap);
  expect(heldFlags.some((f) => (f & (FLAG.down | FLAG.repeat | FLAG.hold)) === (FLAG.down | FLAG.repeat)), `a repeat carries the press and the repeat bit (flags ${heldFlags.join(',')})`).toBe(true);
  expect(heldFlags.some((f) => (f & (FLAG.down | FLAG.repeat | FLAG.hold)) === (FLAG.down | FLAG.repeat | FLAG.hold)), `the sixth repeat carries the hold bit (flags ${heldFlags.join(',')})`).toBe(true);
  // two taps in quick succession: the second press has the double bit
  const doubleBefore = (await report(rt)).keyEvents;
  await rt.ui.tap('LEFT', { until: { drained: true } });
  await rt.ui.tap('LEFT', { until: { drained: true } });
  const twice = await until(rt, (r) => r.keyEvents >= doubleBefore + 4, 'the view got no double tap');
  expect(events_of(twice, DK_KEY_LEFT).slice(-4), 'a double tap: the second press has the double bit').toEqual([FLAG.down, FLAG.tap, FLAG.down | FLAG.double, FLAG.tap]);

  // YES in the view opens the stock text input (another top view); NO leaves it without a call of `done`.
  await tap('YES');
  await until(rt, (r) => r.keyPresses === 1, 'the view got no key press');
  // core/ui pushes the naming screen after the release of YES (the screen acts on a release: pushed at once it would take the release of this press as its own YES)
  await inputOpened();
  const withInput = await fw.vptrs();
  expect(withInput.slice(1), 'under it the view and the stack are as before').toEqual(withView);
  expect((await report(rt)).doneCalls, 'the release of the YES that opened the screen did not answer it').toBe(0);
  await tap('NO');
  await sameStack(withView, 'NO took the naming screen off the stack');
  expect((await report(rt)).doneCalls, 'NO on the text input calls nothing').toBe(0);
  expect((await report(rt)).fullOpen, 'the view is still open under the text input').toBe(1);

  // YES on the text input calls `done` with the start text.
  await tap('YES');
  await tap('YES');
  const done = await until(rt, (r) => r.doneCalls === 1, 'YES on the text input did not call done');
  expect(done.doneText, 'done gets the text as edited (the start text, trailing blanks removed)').toBe('AB');
  await sameStack(withView, 'YES took the naming screen off the stack');

  // NO in the view closes it: `closed` runs and the stack is SETTINGS alone again.
  await tap('NO');
  const closed = await until(rt, (r) => r.closedFull === 1, 'NO in the view did not close it');
  expect(closed.fullOpen).toBe(0);
  // the release of that NO went to our view, not to the SETTINGS menu below it: SETTINGS is still there
  await viewClosed();
  await sameStack(withView.slice(1), 'the view left the stack and SETTINGS stayed');

  // The key default of a full-screen view, on the stock screens below it (docs/design/design-system.md section 15). The view uses only YES and NO; every key it does not use follows the default.
  await leave(rt);
  await pressSettingsRow(rt, row1, rowsWith);
  await opened(0);
  await until(rt, (r) => r.fullOpen === 1, 'the view did not open for the key default');
  const pageStack = await fw.vptrs();
  const base = await report(rt);
  // a plain trig and an arrow are stopped at the page: the view hears the press of each and no release, the stack and the selected track stay as they were, and the page stays open
  await tap('TRIG 3');
  const trig = await until(rt, (r) => r.keyEvents >= base.keyEvents + 1, 'the view got no press of TRIG 3');
  expect(trig.keyEvents, 'a stopped press is not followed by a release for the view').toBe(base.keyEvents + 1);
  await tap('DOWN');
  const arrow = await until(rt, (r) => r.keyEvents >= trig.keyEvents + 1, 'the view got no press of DOWN');
  expect(arrow.keyEvents, 'a stopped press is not followed by a release for the view').toBe(trig.keyEvents + 1);
  expect([arrow.fullOpen, arrow.selectedTrack], 'a stopped trig does not select a track or close the page').toEqual([1, base.selectedTrack]);
  await sameStack(pageStack, 'a stopped trig and arrow left the view stack as it was');
  // TRK + TRIG 5 reaches the stock screen: the TRK view above the page takes the trig, and the track is selected with the page open
  const track = base.selectedTrack === 4 ? 5 : 4;
  await rt.ui.tap(`TRIG ${track + 1}`, { until: { drained: true }, held: 'TRK' });
  const selected = await until(rt, (r) => r.selectedTrack === track, 'TRK + TRIG did not select the track with the page open');
  expect(selected.fullOpen, 'the page is still open').toBe(1);
  await sameStack(pageStack, 'the TRK view left with the TRK release and the page is on top again');
  // PLAY passes on: the transport starts (the step clock of the sequencer moves), and STOP stops it
  const stepAt = portAnchorAddress(device, FIRMWARE[device], 'cf.sequencer.value.current_step');
  const step = async () => (await word(session, stepAt)) >>> 24;
  await tap('PLAY');
  await pollEmulated(session, step, (n) => n !== 0, { emulatedMs: 10_000, message: 'PLAY with the page open did not start the transport' });
  await tap('STOP');
  expect((await report(rt)).fullOpen, 'PLAY and STOP left the page open').toBe(1);
  // a parameter page key closes the page at once and goes on: `closed` runs, and the stock firmware shows the page and closes the SETTINGS menu below
  const closedBefore = (await report(rt)).closedFull;
  await tap('FLTR');
  await until(rt, (r) => r.closedFull === closedBefore + 1 && r.fullOpen === 0, 'a parameter page key did not close the page');
  await viewClosed();
  await pollEmulated(session, () => fw.vptrs(), (v) => v.length < pageStack.length, { emulatedMs: 10_000, message: 'the SETTINGS menu below the page stayed after a page key' });
  await session.expectNoFault('a page key with the page open');

  // The overlay: the second row, a top view, closed by the module.
  await leave(rt);
  await pressSettingsRow(rt, row1 + 1, rowsWith);
  await opened(1);
  const overlay = await until(rt, (r) => r.drawsOverlay > 0, 'the overlay was never drawn');
  expect(overlay.closedOverlay).toBe(0);
  const withOverlay = await fw.vptrs();
  expect(withOverlay[0], 'the overlay is a new top view above SETTINGS').not.toBe(withOverlay[1]);
  expect((await dk.request(REPORT, Uint8Array.of(1))).status, 'the close is queued for tick').toBe(0);
  await until(rt, (r) => r.closedOverlay === 1, 'the overlay did not close');
  await sameStack(withOverlay.slice(1), 'the overlay left the stack');
  await leave(rt);
  // the page key changed the stock page and closed the SETTINGS menu: the stack is exactly the one FLTR gives on the main screen, so our page is gone and nothing leaked
  const back = await fw.vptrs();
  expect(back, 'back on the main screen with the stock parameter page that FLTR selects, and no other view').toEqual(filterStack);
  expect(back.filter((v, i) => v !== mainStack[i]).length, 'the stock parameter page is the only difference from the main stack').toBeLessThanOrEqual(1);

  const path = moduleStorePath(device, 'test/ui-views');
  const unload = async (what: string) =>
    expect(await dk.unloadAndWait(path), what).toEqual({ result: 0, unloaded: true });
  const reload = async () => {
    expect(await dk.loadAndWait(path), 'the module loads again').toEqual({ result: 0, unloaded: false });
    expect((await dk.modules()).map((m) => m.name)).toContain('test/ui-views');
  };

  // An unload takes an open view off the stack and removes the rows, without a fault.
  await pressSettingsRow(rt, row1, rowsWith);
  await opened(0);
  await until(rt, (r) => r.fullOpen === 1, 'the view did not open before the unload');
  const beforeUnload = await fw.vptrs();
  await unload('the unload of a module that has views, rows and no menu');
  await viewClosed();
  await sameStack(beforeUnload.slice(1), 'only the SETTINGS menu is left under the removed view');
  await session.expectNoFault('the unload closed the view');
  // the unload marks the stock list dirty and core/ui rebuilds it on the next UI pass, here with the SETTINGS menu still on the stack: the rows of the module go without a project change
  await pollEmulated(session, () => fw.topMenuItems(), (n) => n === rowsBefore, { emulatedMs: 10_000, message: 'the open SETTINGS list still has the rows of the unloaded module' });
  await leave(rt);
  expect((await dk.modules()).map((m) => m.name), 'the module is not loaded').not.toContain('test/ui-views');
  expect(await stockRows(), 'a SETTINGS menu opened after the unload has no rows of the module').toBe(rowsBefore);
  await session.expectNoFault('the SETTINGS menu after the unload');

  // The pool is not stuck: the module loads again and opens a view (a slot of the unloaded one is free).
  await reload();
  expect(await stockRows(), 'the rows are back').toBe(rowsBefore + 2);
  await pressSettingsRow(rt, row1, rowsWith);
  await opened(0);
  await until(rt, (r) => r.fullOpen === 1, 'a view of the reloaded module did not open');
  await tap('NO');
  await viewClosed();
  await until(rt, (r) => r.closedFull === 1, 'the view of the reloaded module did not close');
  await leave(rt);

  // An unload with the SETTINGS menu open: the open list is built again without the module's rows (a row that the old list held would run nothing: unit test `after_an_unload_the_old_stock_row_does_nothing`).
  await tap('SETTINGS');
  await pollEmulated(session, () => fw.topMenuItems(), (n) => n === rowsWith, { emulatedMs: 10_000, message: 'the SETTINGS list of the reloaded module has no rows' });
  await unload('the unload with the SETTINGS menu open');
  await pollEmulated(session, () => fw.topMenuItems(), (n) => n === rowsBefore, { emulatedMs: 10_000, message: 'the SETTINGS list was not built again after the unload' });
  await session.expectNoFault('the rebuild of the open SETTINGS list');
  await leave(rt);

  // An unload with the text input open: YES calls nothing of the unloaded module, the screen goes, and a text input of the reloaded module works.
  await reload();
  await pressSettingsRow(rt, row1, rowsWith);
  await opened(0);
  await until(rt, (r) => r.fullOpen === 1, 'the view did not open for the text input case');
  await tap('YES');
  await until(rt, (r) => r.keyPresses === 1, 'the view got no key press');
  await inputOpened();
  const inputUp = await fw.vptrs();
  await unload('the unload with a view and a text input open');
  await viewClosed();
  await sameStack([inputUp[0]!, ...inputUp.slice(2)], 'the naming screen and SETTINGS are left');
  await tap('YES'); // the naming screen answers YES: its `done` belongs to code that is gone and must not run
  await sameStack(inputUp.slice(2), 'YES closed the naming screen');
  await session.expectNoFault('YES on a text input of an unloaded module');
  await leave(rt);
  await reload();
  await pressSettingsRow(rt, row1, rowsWith);
  await opened(0);
  await until(rt, (r) => r.fullOpen === 1, 'the view did not open after the reload');
  await tap('YES');
  await tap('YES');
  const again = await until(rt, (r) => r.doneCalls === 1, 'a text input of the reloaded module did not call done (the input is stuck)');
  expect(again.doneText).toBe('AB');
}

runtimeTests('a content module adds SETTINGS rows, opens a full-screen view and an overlay, takes text input, and an unload closes its view and rows', expectUiViews, {
  dsp: 'zero',
  devices: devicesOf((device) => emulatorSetHas(device, 'core/ui')),
});
