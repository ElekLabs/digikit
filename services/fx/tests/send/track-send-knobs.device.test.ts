import { pollUntil, word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { expect, test } from 'vitest';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { FX } from '@digi/regression/runtime/fixtures.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import { amountShown, selectTrack, setAmount, soundImage } from '@digi/regression/runtime/fx-track-ui.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { overlayWrites } from '@digi/regression/runtime/write-safety.ts';
import { sendKey, trackRouteSuite } from './track-send-support.ts';

// Track FX send page (setup: track-send-support.ts), send knob legs on the link responder: a send knob changes only its Sound word, the track DSP amounts in the registry row and the
// stored settings; the page reads back the amount per track; a master effect leaves the stock FX1 page. Every assertion reads what the ColdFire wrote. That the send is audible is
// the sharc leg in send-pcm.device.test.ts; that a card with no content module draws the stock pages is stock-parity.device.test.ts.

trackRouteSuite('route-knobs', { machines: [], initial: 'send', presets: ['send', 'master', 'machines'], dsp: 'link' }, (t) => {
  const { device, context, chain, amounts, capacity, settings, pageTwo, booter } = t;
  const boot = booter('send');
  // FX1 of the send card, for the master leg
  let sendPage1 = '';
  test('send knobs affect only their Sound word, track DSP amounts and settings', async () => {
    const { runtime, state } = await boot('send', [FX], 'send');
    const { session } = runtime;
    const { profile, artifacts } = context;
    expect(state.results).toEqual([0]);
    expect((await chain(runtime))[0]![0]).not.toBe(0xffffffff);
    const classes = profile.value_classes;
    // the value class words of the stock class table: the send knob has no p-lock control, the stock send template has one
    expect((await word(session, classes + 0x44 * profile.fx.template_percent)) & 9).not.toBe(0);
    expect((await word(session, classes + 0x44 * profile.fx.send_template)) & 9, 'stock send lock control').toBe(0);
    await capacity(runtime, 1);
    await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
    const page1 = await shot(session, artifacts, 'send-page1');
    sendPage1 = page1;
    await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
    const page2 = await shot(session, artifacts, 'send-page2-track1');
    expect(page2).not.toBe(page1);
    await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
    expect(await shot(session, artifacts, 'send-page1-again')).toBe(page1);
    await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
    const before = await soundImage(session, profile, 0);
    for (const index of profile.fx.send_indices) expect(before[0x14 / 2 + index]).toBe(0);
    await setAmount(runtime, profile, 'ENC A', 0, 40);
    await shot(session, artifacts, 'send-turning');
    const after = await soundImage(session, profile, 0);
    expect(
      after.flatMap((value, index) => (value === before[index] ? [] : [index])),
      'no other Sound word changes, record slot included',
    ).toEqual([0x14 / 2 + profile.fx.send_indices[0]!]);
    // the hook copies the knob into the registry row on a later tick: wait on the row words, not a fixed span
    const first = await pollUntil(runtime.clock, () => amounts(runtime), (v) => v[0] === 40, { withinMs: 5000, message: 'the send amount of track 1 reaches the registry row' });
    expect(first).toEqual([40, ...Array(15).fill(0)]);
    await pageTwo(runtime);
    const at40 = await shot(session, artifacts, 'send-page2-track1-40');
    await selectTrack(runtime, 2);
    await shot(session, artifacts, 'send-page2-track2-after-select');
    expect(await amountShown(session, profile, 1)).toBe(0);
    await pageTwo(runtime);
    await shot(session, artifacts, 'send-page2-track2-0');
    await setAmount(runtime, profile, 'ENC A', 1, 100);
    await shot(session, artifacts, 'send-turning-track2');
    const both = await pollUntil(runtime.clock, () => amounts(runtime), (v) => v[1] === 100, { withinMs: 5000, message: 'the send amount of track 2 reaches the registry row' });
    expect(both.slice(0, 2)).toEqual([40, 100]);
    await selectTrack(runtime, 1);
    await pageTwo(runtime);
    const back = await shot(session, artifacts, 'send-page2-track1-back');
    expect(back === at40 || (await amountShown(session, profile, 0)) === 40).toBe(true);
    await runtime.ui.wait({ ms: 2600, why: SETTLE });
    const stored = await settings(runtime, 'send-after');
    expect(stored.seq).toBeGreaterThan(1);
    expect(stored.entries.get(sendKey)?.startsWith('2864'), 'the stored amounts of tracks 1 and 2').toBe(true);
    const writes = overlayWrites(stored.overlay, device);
    record(artifacts, 'send-store-writes', writes);
    const allowed = [
      profile.settings.copy_a,
      profile.settings.copy_b,
      profile.selection.copy_a,
      profile.selection.copy_b,
    ];
    expect(writes.store_sectors.every((sector) => allowed.includes(sector))).toBe(true);
    expect(
      writes.store_sectors.some((sector) => sector === profile.settings.copy_a || sector === profile.settings.copy_b),
    ).toBe(true);
  });

  test('a master effect leaves the stock FX1 page and takes no send cell', async () => {
    const fx1 = async (runtime: TestRuntime, tag: string) => {
      const before = await runtime.session.frameHash();
      await runtime.ui.tap('FX', {
        until: { state: () => runtime.session.frameHash(), done: (now) => now !== before, what: 'the FX page is drawn' },
      });
      return shot(runtime.session, context.artifacts, tag);
    };
    // a card with no effect draws the stock page (stock-parity.device.test.ts compares it with the untouched firmware)
    const empty = await fx1((await boot('empty', [], 'machines')).runtime, 'empty-fx1');
    const { runtime, state } = await boot('master', [FX], 'master');
    expect(state.results).toEqual([0]);
    expect((await chain(runtime))[0]![0]).not.toBe(0xffffffff);
    expect(await fx1(runtime, 'master-fx1')).toBe(empty);
    await capacity(runtime, 0);
    expect(sendPage1, 'the send page the hook adds is not the stock one').not.toBe(empty);
  });
});
