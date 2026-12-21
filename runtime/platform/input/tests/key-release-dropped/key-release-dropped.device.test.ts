import { pollUntil, readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { deviceProfile, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';

/**
 * What only the firmware shows of the dropped key releases of core/input (finding 220): the button decoder drops the release of a key that a stock view swallowed, and core/input queues a
 * record of its own for it. Hold FUNC, press and release a key that the stock view swallows (FLTR on the Digitakt II and the Digitone II, DOWN on the Syntakt): the decoder clears the bit of its
 * swallow map at the release, and the capture entry of the key, which the press set, is 0 after it, because the recovered release reached the capture through the UI loop. Waits are on those
 * two readbacks, never wall time. The stock view stack is what it was before the script, and PLAY, a key that no view swallows, gives the same counters as before it: its release reaches the
 * walker and no record is queued. The store, the seam and the rules are unit and assembly tests (`keys/src/dropped_releases`, `key_walk/tests.rs`, `key_release_dropped.rs`, `ui_loop_consumer.rs`).
 */
const INFO = 'input_keys_info';
// the words of `input_keys_info` (src/rs/src/keys_info.rs): version, the capture table and its length, the counters, the dropped releases' counters
const W_VERSION = 1;
const W_CAPTURE = 9;
const W_COUNTERS = 11;
const W_DROPPED = 13;
const W_DROPPED_LEN = 14;
// the counters (`Counters`, runtime/platform/input/keys/src/counters.rs) and the dropped ones (`DroppedCounters`)
const KC_STALE = 6;
const KD_LOST = 0;
const KD_DELIVERED = 1;
// the swallow map is one byte per channel; the decoder's next table starts 0x10 after it
const SWALLOW_MAP_BYTES = 16;
const WITHIN = { withinMs: 10_000 } as const;

cardRigs('dropped key releases: the release of a swallowed key reaches the capture', { devices: devicesOf(() => true), dsp: 'zero', symbols: [...CARD_SYMBOLS, INFO], initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('hold FUNC, press and release a swallowed key: the swallow bit and the capture entry clear, PLAY is unchanged', async () => {
    const rt = await h.load('key-release-dropped', { modules: [], selection: [] });
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const read = emulatorRead(rt.session);
    const stack = async () => (await readViewStack(read, facts)).map((v) => v.vptr);
    const word = async (at: number) => Buffer.from(await read(at, 4)).readUInt32BE(0);
    const info = planSymbol(h.plan, INFO);
    expect(await word(info + 4 * W_VERSION), 'input_keys_info has the dropped-release counters (version 3)').toBeGreaterThanOrEqual(3);
    const table = async (at: number, len: number) => Buffer.from(await read(at, 4 * len));
    const counter = async (word0: number, lenWord: number | undefined, i: number) => {
      const at = await word(info + 4 * word0);
      const n = lenWord === undefined ? i + 1 : await word(info + 4 * lenWord);
      return (await table(at, n)).readUInt32BE(4 * i);
    };
    const stale = () => counter(W_COUNTERS, undefined, KC_STALE);
    const delivered = () => counter(W_DROPPED, W_DROPPED_LEN, KD_DELIVERED);
    const lost = () => counter(W_DROPPED, W_DROPPED_LEN, KD_LOST);

    // the swallow map of the decoder: the literal at the decoder's +0x54 holds its address
    const mapLit = portAnchorAddress(h.device, FIRMWARE[h.device], 'cf.input.site.key_decoder.swallow_map_lit');
    const swallowed = async () => Array.from(await read(await word(mapLit), SWALLOW_MAP_BYTES)).some((b) => b !== 0);
    const capture = async (code: number) => word((await word(info + 4 * W_CAPTURE)) + 4 * code);

    // the key the stock view swallows under FUNC: the page key FLTR on the devices with the stock page view of the Digitakt II and the Digitone II, DOWN (ModSetupView) on the one whose DSP is a peer
    // (finding 220). The capture table is indexed by the firmware's key index, `[input.keys]` of the device file.
    const profile = deviceProfile(h.device) as unknown as { input: { keys: Record<string, number> }; capabilities: { dsp?: string } };
    const code = (name: string): number => {
      const index = profile.input.keys[name];
      if (index === undefined) throw new Error(`${h.device} has no firmware key index for ${name}`);
      return index;
    };
    const key = profile.capabilities.dsp === 'peer' ? 'DOWN' : 'FLTR';
    const keyCode = code(key);

    const before = await stack();
    const staleBefore = await stale();
    const func = code('FUNC');
    await rt.ui.hold('FUNC', true, { state: () => capture(func), done: (entry: number) => entry !== 0, what: 'the press of FUNC reached the walker', ...WITHIN });
    expect(await swallowed(), 'FUNC alone swallows nothing').toBe(false);
    await rt.ui.hold(key, true, { state: swallowed, done: (on: boolean) => on, what: `the stock view swallowed ${key}: its bit is set in the swallow map`, ...WITHIN });
    expect(await capture(keyCode), 'the press recorded the key for the stock walker').not.toBe(0);
    await rt.ui.hold(key, false, { state: swallowed, done: (on: boolean) => !on, what: `the decoder cleared the swallow bit at the release of ${key}`, ...WITHIN });
    // the decoder queued no record of its own for this release: the recovered one reaches the capture through the UI loop
    await pollUntil(rt.clock, () => capture(keyCode), (entry: number) => entry === 0, { withinMs: 10_000, message: `the capture entry of ${key} is 0 after its release`, intervalMs: 50 });
    expect(await delivered(), 'one dropped release was delivered').toBe(1);
    expect(await lost(), 'no release was lost for want of a slot').toBe(0);
    await rt.ui.hold('FUNC', false, { state: () => capture(func), done: (entry: number) => entry === 0, what: 'the release of FUNC reached the walker', ...WITHIN });
    // the chord is the stock view's own (it may push its page or rebuild a view); the classes of the views it sits on are what they were before the script
    const after = await stack();
    expect(after.slice(after.length - before.length), 'the stock view stack under the chord\'s page is what it was before the script').toEqual(before);

    // PLAY: no view swallows it, so its release reaches the walker and nothing is queued for it
    const deliveredBefore = await delivered();
    const play = code('PLAY');
    await rt.ui.hold('PLAY', true, { state: () => capture(play), done: (entry: number) => entry !== 0, what: 'the press of PLAY reached the walker and recorded its entry', ...WITHIN });
    await rt.ui.hold('PLAY', false, { state: () => capture(play), done: (entry: number) => entry === 0, what: 'the release of PLAY reached the walker and cleared its entry', ...WITHIN });
    expect(await delivered(), 'PLAY queued no dropped release').toBe(deliveredBefore);
    expect(await stale(), 'no entry was left behind by a release that never came').toBe(staleBefore);
    await rt.session.expectNoFault('dropped key release');
  });
});
