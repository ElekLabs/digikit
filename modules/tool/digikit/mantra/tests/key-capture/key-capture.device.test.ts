import { readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';

/**
 * What only the firmware shows of the key capture of core/input: the stock `TrackSelectionView` is pushed by the TRK press and leaves on the TRK release, so the release must reach it
 * although a module page (mantra's, opened by [TRK]+[PAGE]) is the top view by then. Hold TRK, tap PAGE, release TRK inside the page, tap NO, tap PLAY (the stock "clear TRK preset" dialog
 * is TRK held + PLAY): the stack is what it was before the script, no dialog opened, and the capture table is empty. The page opens on every device (each device's TRK key id comes from its device file). Waits are on view-stack changes, never wall time. The capture rules are unit tests (`runtime/platform/input/keys/src/key_walk/tests.rs`, `runtime/platform/ui/host/tests/views.rs`).
 */
const MANTRA = 'digikit/mantra';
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
});
