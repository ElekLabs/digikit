import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { digest, ownCard, reach, run, SECOND } from './ready-pair.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the firmware's state after a restore equals its state after a cold boot: the digest, frame and LEDs of the pair are the machine's, read through the daemon",
  dsp: 'zero',
  plusdrive: true,
});

/**
 * Controller contract, boot and restore: a card boots cold to ready; the snapshot that boot left restores to ready; and the restored pair
 * is the cold pair. The same card loaded by `start: cold` and by `start: snapshot` reaches ready at one instruction count with one state
 * digest (registers, RAM, peripherals, card), and one emulated second later both digests are still equal. The frame and the LEDs (`leds.get`) are equal at ready and a second later: the firmware rewrites an LED only when it changes, so the
 * snapshot carries the panel decoder's state (docs/findings/186-restore-leds.md). Firmware only: what the firmware computes after a restore.
 */
cardRigs('boot and restore', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS], hold: true }, (h) => {
  test('a cold boot and a restore of the same card are the same machine', async () => {
    const card = await ownCard(h);
    await h.boot(card);
    await h.ready();
    const { session } = h.runtime;
    const frame = () => session.frameHash();
    const leds = async () => {
      const { leds: lit, rgb } = await session.leds();
      return { leds: lit, rgb };
    };
    const seen = async () => ({ frame: await frame(), ...(await leds()) });

    const cold = await reach(session, card, 'cold');
    expect(cold.start_used, 'the first load boots cold').toBe('cold');
    const coldAtReady = await seen();
    await run(session, SECOND);
    const coldLater = { digest: await digest(session), ...(await seen()) };

    const restored = await reach(session, card, 'snapshot');
    expect(restored.start_used, 'the next load restores the snapshot the cold boot left').toBe('snapshot-cache');
    expect(restored.cache_hit).toBe(true);
    expect(restored.icount, 'ready at the same instruction').toBe(cold.icount);
    expect(restored.digest, 'the same state at ready').toBe(cold.digest);
    expect(await seen(), 'the same frame and LEDs at ready').toEqual(coldAtReady);
    await run(session, SECOND);
    expect(
      { digest: await digest(session), ...(await seen()) },
      'the same state, frame and LEDs a second later',
    ).toEqual(coldLater);
  }, 900_000);
});
