import { expect, test } from 'vitest';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { ownCard, reach, run } from './ready-pair.ts';

/**
 * Controller contract, input injection: an input scheduled for an instruction count (`at_instr`) is delivered at exactly that count, on
 * the paused daemon, however the chunks of the run fall. A tap is a press at its count and a release one hold later; an input in the past
 * is refused. The same schedule on a cold boot and on a restore
 * of it gives the same frame: the clock the inputs count from restarts with the restore. Firmware only: the frame is what the firmware
 * draws for the press.
 */
type Recorded = { scenario: { events: { at_instr?: number }[] } };
const atCounts = async (session: Parameters<typeof rpc>[0]) =>
  (await rpc<Recorded>(session, 'inputs.recorded')).scenario.events.map((e) => e.at_instr);

cardRigs('input injection', { dsp: 'zero', roots: RT, symbols: [...CARD_SYMBOLS], hold: true }, (h) => {
  test('scheduled inputs land at their instruction counts, from a cold boot and from a restore', async () => {
    const card = await ownCard(h);
    await h.boot(card);
    await h.ready();
    const { session } = h.runtime;
    const PLAY = session.key('PLAY');
    const HOLD = 2_000_000;

    const pressed = async (start: 'cold' | 'snapshot') => {
      await reach(session, card, start);
      const before = await session.frameHash();
      await run(session, 1_000_000); // the clock counts from the load: step so that a count lies in the past
      const elapsed = Number((await session.status()).elapsed);
      await expect(rpc(session, 'input.button', { code: PLAY, down: true, at_instr: elapsed - 1 })).rejects.toThrow(
        /in the past/,
      );
      const at = elapsed + 1_000_000;
      const placed = await rpc<{ scheduled_at: number; release_at: number }>(session, 'input.tap', {
        code: PLAY,
        hold: HOLD,
        at_instr: at,
      });
      expect(placed, 'the answer names both counts').toMatchObject({ scheduled_at: at, release_at: at + HOLD });
      await run(session, 400_000); // short of the press: nothing recorded yet
      expect(await atCounts(session)).toEqual([]);
      await run(session, 5_000_000);
      expect(await atCounts(session), 'press and release at their counts').toEqual([at, at + HOLD]);
      await run(session, 130_000_000 / 4);
      return { before, after: await session.frameHash() };
    };

    const cold = await pressed('cold');
    expect(cold.after, 'the press changes the frame').not.toBe(cold.before);
    expect(await pressed('snapshot'), 'a restore takes the input as the cold boot did').toEqual(cold);
  }, 900_000);
});
