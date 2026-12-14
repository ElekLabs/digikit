import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { ownCard, reach, run, SECOND } from './ready-pair.ts';

/**
 * Controller contract, coverage and restore: recording does not force a cold boot. With coverage ranges set, a load by `start: snapshot` still
 * restores the snapshot, and the code the restored machine runs is recorded (the restore starts a core with no cached decodes, and arming evicts
 * those of the ranges). Firmware only: the code the restored firmware runs.
 */
cardRigs('coverage and restore', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS], hold: true }, (h) => {
  test('a load with coverage set restores the snapshot and records what runs after it', async () => {
    const card = await ownCard(h);
    await h.boot(card);
    await h.ready();
    const { session } = h.runtime;
    await reach(session, card, 'cold');
    await session.client.coverageStart([[0, 0xffff_ffff]]);

    const restored = await reach(session, card, 'snapshot');
    expect(restored.start_used, 'a recording restores the snapshot').toBe('snapshot-cache');
    await run(session, SECOND / 10);
    const dump = await session.client.coverageDump(false);
    expect(dump.hits.length, 'the restored firmware ran code that was recorded').toBeGreaterThan(0);
  }, 900_000);
});
