import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { digest, ownCard, reach, run, SECOND } from './ready-pair.ts';

/**
 * Controller contract, boot and restore: a card boots cold to ready; the snapshot that boot left restores to ready; and the restored pair
 * is the cold pair. The same card loaded by `start: cold` and by `start: snapshot` reaches ready at one instruction count with one state
 * digest (registers, RAM, peripherals, card), and one emulated second later both digests are still equal. The frame is equal at ready and a second later. The LEDs are not: after a restore `leds.get` reads dark where a cold
 * boot reads the panel's lit state, and a second on the guest does not rewrite them (open: docs/findings/186-restore-leds.md). Firmware only: what the firmware computes after a restore.
 */
cardRigs('boot and restore', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS], hold: true }, (h) => {
  test('a cold boot and a restore of the same card are the same machine', async () => {
    const card = await ownCard(h);
    await h.boot(card);
    await h.ready();
    const { session } = h.runtime;
    const frame = () => session.frameHash();
    const seen = async () => ({ frame: await frame() });

    const cold = await reach(session, card, 'cold');
    expect(cold.start_used, 'the first load boots cold').toBe('cold');
    const coldAtReady = await frame();
    await run(session, SECOND);
    const coldLater = { digest: await digest(session), ...(await seen()) };

    const restored = await reach(session, card, 'snapshot');
    expect(restored.start_used, 'the next load restores the snapshot the cold boot left').toBe('snapshot-cache');
    expect(restored.cache_hit).toBe(true);
    expect(restored.icount, 'ready at the same instruction').toBe(cold.icount);
    expect(restored.digest, 'the same state at ready').toBe(cold.digest);
    expect(await frame(), 'the same frame at ready').toBe(coldAtReady);
    await run(session, SECOND);
    expect(
      { digest: await digest(session), ...(await seen()) },
      'the same state and frame a second later',
    ).toEqual(coldLater);
  }, 900_000);
});
