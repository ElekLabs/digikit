import { pollUntil, readViewStack, scheduledTurns, viewStackFacts, word as guestWord } from '@digi/test-support';
import { oledPixel } from '@digi/workbench-core/oled-frame.ts';
import { createServiceClient } from '@digi/module-ui';
import { deviceQueryChannel } from '@digi/workbench-core/module-ui/device-queries.ts';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { lengthPerTrack, setPatternLength } from '@digi/regression/runtime/sequencer-song.ts';
import { Mantra } from '../../workbench/gen/mantra_pb.js';

/**
 * The key capture of core/input on a real firmware.
 * The TRK press pushes the stock `TrackSelectionView`, and the TRK release must reach it,
 * although mantra's page (TRK + PAGE) is on top then.
 * The script: hold TRK, tap PAGE, release TRK, tap NO, tap PLAY. PLAY with TRK held opens a dialog.
 * The view stack must be as before, no dialog, and an empty capture table.
 * Waits are on view stack changes. Unit tests cover the capture rules.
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
// For the pattern page test: pattern length, project settings (project + 0x30), record
// (settings + 0x10), page word (+0x18) and the steps row (x 22 + 26g + 6i, y 46).
const LENGTH = 24;
const SETTINGS = 0x30;
const RECORD = 0x10;
const PAGE_WORD = 0x18;
const STEPS_X = 22;
const STEPS_Y = 46;
// the dot of a step with no trig, from the step's corner
const DOT_X = 2;
const DOT_Y = 3;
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
    // the page opens on top of the TRK view, on every device
    const open = await stack();
    await rt.ui.hold('TRK', false, { stack: (now) => now.length === before.length + 1, withinMs: 10_000, what: 'the TRK release reached the stock view that took its press' });
    // the stock view that took the TRK press gets the release; the page stays
    const released = await stack();
    expect(released[0], 'the page is still the top view').toBe(open[0]);
    expect(released.slice(1), 'under the page the stack is as before the script').toEqual(before);
    // NO acts after all keys are up: the table of held keys is empty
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
   * The pattern page (finding 212) is one value in the project settings. The stock PAGE key changes
   * it in grid recording, and the steps row follows.
   * The test makes the pattern 24 steps long, so page 2 has 8 steps.
   * With RECORD on, a PAGE tap on the knob page reaches the firmware, which moves to page 1.
   * The test reads the page word in memory and the row in the frame.
   * Waits are on those states and on the LED frame after RECORD.
   */
  test('PAGE under the knob page moves the pattern page of the trig keys and the drawn row follows it', async () => {
    const rt = await h.load('knob-page-steps', { modules: [MANTRA], selection: [moduleStorePath(h.device, MANTRA)] });
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const decl = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    // With the pattern's per-track mode (Syntakt) the first track can be short,
    // so select track 2 (TRK + TRIG 2), which has several pages.
    const own = await lengthPerTrack(rt, h.device);
    if (!own) await setPatternLength(rt, h.device, LENGTH);
    if (own) {
      await rt.ui.hold('TRK', true, DRAINED);
      await rt.ui.tap('TRIG 2', { until: DRAINED });
      await rt.ui.hold('TRK', false, DRAINED);
    }
    const secondPage = own ? 16 : LENGTH - 16;

    // the project's settings value record: project pointer, settings at +0x30, the record at settings + 0x10, the page word at record + 0x18
    const pageOf = async () => guestWord(rt.session, (await guestWord(rt.session, (await guestWord(rt.session, decl('cf.project.value.project_ptr'))) + SETTINGS + RECORD)) + PAGE_WORD);
    // the steps row (mantra_steps.c): a step with a trig lights its corner, a step with no trig its dot
    const steps = async () => {
      const got = await rt.session.client.framebufferGet({ data: true });
      const frame = new Uint8Array(Buffer.from(got.data_b64!, 'base64'));
      let drawn = 0;
      for (let at = 0; at < 16; at++) {
        const x = STEPS_X + GROUP_PITCH * Math.floor(at / 4) + STEP_PITCH * (at % 4);
        if (oledPixel(frame, x, STEPS_Y) || oledPixel(frame, x + DOT_X, STEPS_Y + DOT_Y)) drawn++;
      }
      return drawn;
    };
    const rowAndPage = async () => ({ page: await pageOf(), steps: await steps() });
    const stack = async () => (await readViewStack(emulatorRead(rt.session), facts)).map((v) => v.view);

    const before = await stack();
    const initialLeds = (await rt.session.leds()).leds;
    await rt.ui.tap('RECORD', { until: { state: async () => (await rt.session.leds()).leds, done: (leds) => leds !== initialLeds, what: 'the LED frame to change after RECORD' } });
    await rt.ui.hold('TRK', true, { stack: (now) => now.length > before.length, what: 'TRK to push its view' });
    const held = await stack();
    await rt.ui.tap('PAGE', { until: { stack: (now) => now.length === held.length + 1 && now[0]!.view !== held[0], what: 'the mantra page to open on TRK + PAGE' } });
    await rt.ui.hold('TRK', false, { stack: (now) => now.length === before.length + 1, what: 'the TRK view to leave under the page' });
    await pollUntil(rt.clock, rowAndPage, (now) => now.page === 0 && now.steps === 16, { ...WITHIN, message: 'the page to start on page 0 with 16 steps' });

    await rt.ui.tap('PAGE', { until: { state: rowAndPage, done: (now) => now.page === 1 && now.steps === secondPage, what: `the firmware's page to be 1 and the row ${secondPage} steps after PAGE` } });
    await rt.ui.tap('NO', { until: { stack: (now) => now.length === before.length, what: 'NO to close the page' } });
    await rt.session.expectNoFault('knob page steps');
  });
  /**
   * The ON cell on a real firmware: the page's input callback runs as the UI module.
   * So the page only writes the setting, and the module's tick claims the track.
   * (The sequencer refuses a claim in the callback with DK_E_CONTEXT.)
   * The test turns ON, waits until GetState lists the track, and checks that no claim was refused.
   * It reads the debug log, as the runtime's small ring does not keep warnings.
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
    await scheduledTurns(rt.session, rt.clock).turnUntil('ENC A', driven, (now) => now.length === 1);
    const log = await h.usb(rt, (dk) => dk.readLog());
    const text = (words: number[]) => String.fromCharCode(...words.flatMap((w) => [w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff]).filter((b) => b > 0));
    expect(log.filter((e) => text(e.args.slice(0, 4)).startsWith('mantra claim')), 'the tick claimed the track: nothing was refused').toEqual([]);
    await rt.session.expectNoFault('knob page on');
  });
});
