import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { loadedCodeRange } from '@digi/regression/runtime/device-data.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { ownCard, reach, run, SECOND } from './ready-pair.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware: 'the code the restored firmware runs after a snapshot load with coverage ranges set',
  dsp: 'zero',
  plusdrive: true,
});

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
    const [lo, hi] = loadedCodeRange(h.device, session.options.firmware);
    await session.client.coverageStart([[lo, hi]]);

    const restored = await reach(session, card, 'snapshot');
    expect(restored.start_used, 'a recording restores the snapshot').toBe('snapshot-cache');
    const before = await session.client.coverageDump(false);
    expect(before.hits, 'the restore itself runs no guest code').toHaveLength(0);
    await run(session, SECOND / 10);
    const dump = await session.client.coverageDump(false);
    // the runtime's tick, ISRs and menu code ran after the restore: all of it in the loaded range, and a good part of it (init alone would be a few hundred)
    expect(dump.hits.length, 'the restored runtime ran code that was recorded').toBeGreaterThan(200);
    expect(
      dump.hits.every((a: number) => a >= lo && a < hi),
      'every hit is inside the recorded range',
    ).toBe(true);
  }, 900_000);
});
