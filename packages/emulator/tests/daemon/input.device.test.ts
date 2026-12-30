import { expect, test } from 'vitest';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { ownCard, reach, run } from './ready-pair.ts';

/**
 * Controller contract, input injection: an input scheduled for an instruction count (`at_instr`) is delivered at the same count from the schedule on
 * every start, on the paused daemon, however the chunks of the run fall. A tap is a press at its count and a release one hold later; an input in the past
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
    const KEY = session.key('SRC');
    const HOLD = 2_000_000;

    const pressed = async (start: 'cold' | 'snapshot') => {
      await reach(session, card, start);
      const before = await session.frameHash();
      await run(session, 1_000_000); // the clock counts from the load: step so that a count lies in the past
      const elapsed = Number((await session.status()).elapsed);
      await expect(rpc(session, 'input.button', { code: KEY, down: true, at_instr: elapsed - 1 })).rejects.toThrow(
        /in the past/,
      );
      const known = (await atCounts(session)).length; // the boot's own presses are in the record already
      const icount = Number((await session.status()).icount);
      const at = elapsed + 1_000_000;
      const placed = await rpc<{ scheduled_at: number; release_at: number }>(session, 'input.tap', {
        code: KEY,
        hold: HOLD,
        at_instr: at,
      });
      expect(placed, 'the answer names both counts').toMatchObject({ scheduled_at: at, release_at: at + HOLD });
      await run(session, 400_000); // short of the press: nothing recorded yet
      expect(await atCounts(session)).toHaveLength(known);
      await run(session, 5_000_000);
      const [down, up, ...more] = (await atCounts(session)).slice(known);
      expect(more, 'the press and the release only').toEqual([]);
      expect(up! - down!, 'the release one hold after the press').toBe(HOLD);
      await run(session, 130_000_000 / 4);
      // the count of the press from where the schedule was made: the same on every start
      return { at: down! - icount, before, after: await session.frameHash() };
    };

    const cold = await pressed('cold');
    expect(cold.after, 'the press changes the frame').not.toBe(cold.before);
    expect(await pressed('snapshot'), 'a restore takes the input as the cold boot did').toEqual(cold);
  }, 900_000);

  test('the NO that closes the boot dialog is let go in time, and the snapshot of the boot holds no key', async () => {
    const card = await ownCard(h, 'auto-no-card');
    await h.boot(card);
    await h.ready();
    const { session } = h.runtime;
    const NO = session.key('NO');
    const HOLD = 2_000_000; // NO_HOLD of the engine
    const irqs = async () => Number((await session.status()).cf.input_irqs);
    /** A press of NO reaches the firmware: a key that is down already sends nothing. */
    const pressReaches = async () => {
      const before = await irqs();
      await rpc(session, 'input.button', { code: NO, down: true });
      await run(session, 1_000_000);
      return (await irqs()) > before;
    };

    await reach(session, card, 'cold', true);
    await run(session, HOLD + 1_000_000);
    expect(await atCounts(session), 'pressed at ready, let go one hold later').toEqual([0, HOLD]);
    expect(await pressReaches(), 'the first NO of the user after a cold boot').toBe(true);

    await reach(session, card, 'snapshot');
    expect(await pressReaches(), 'the first NO after a restore, with no press by the daemon').toBe(true);

    // a load that asks for the NO and is replaced before it runs: the next load did not ask, so nothing is pressed
    await reach(session, card, 'snapshot', true);
    await reach(session, card, 'cold');
    await run(session, HOLD + 1_000_000);
    expect(await atCounts(session), 'the NO of the load before is not pressed').toEqual([]);
  }, 900_000);
});
