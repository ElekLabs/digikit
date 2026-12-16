import { encoder } from './keys.ts';
import { waitClock, type Clock } from './emulated-clock.ts';
import { type Session } from './device/session.ts';
import { MS } from './session-policy.ts';

export { Input, type Key } from '@digi/target';

/** Emulated time between bursts of `turnTo`: ten ticks of the stock filter, which take its velocity to a few percent. */
const SETTLE_MS = 1000;

/**
 * Scheduled encoder turns on the daemon's input clock. The stock encoder filter (finding 201) swallows the first counts after rest, locks out the
 * counts that follow a step and accelerates by event rate, so a fast burst moves a value much further than the same turns with a wait between them
 * and one event may move nothing. `burst` sends events and does not look at the value; `turnUntilMoved` and `turnTo` read the value and turn as
 * far as it takes, so no test holds a count of events of the filter. The calls wait in emulated time on `clock`.
 */
export function scheduledTurns(session: Pick<Session, 'client'>, clock: Clock) {
  const { client } = session;
  async function untilMs(target: number): Promise<void> {
    while ((await clock.now()) < target) await clock.pause(20);
  }
  /** `count` turns of `detents` each, `gapMs` apart. Returns after the last event plus 30 ms. */
  async function burst(name: string, count: number, detents = 4, gapMs = 7.5): Promise<void> {
    const code = encoder(name);
    // offsets from the daemon's count at placement: a count read here is passed by the time the call arrives
    const events = Array.from({ length: count }, (_, i) => ({
      at_instr: Math.round((5 + i * gapMs) * MS),
      turn: code,
      detents,
    }));
    const { base } = await client.inputSchedule(events, true);
    await untilMs((base + events.at(-1)!.at_instr) / MS + 30);
  }
  /**
   * One event of `detents` at a time until `read()` returns another value than it did, then that value and the events it took. A stepped value
   * moves after the filter's dead zone or lockout has swallowed some events; each event is followed by a settle of 100 ms of emulated time
   * (the filter's tick: nothing observable).
   */
  async function turnUntilMoved(
    name: string,
    read: () => Promise<number>,
    detents = 4,
    { maxEvents = 16 } = {},
  ): Promise<{ value: number; events: number }> {
    const before = await read();
    for (let events = 1; events <= maxEvents; events++) {
      await burst(name, 1, detents);
      await waitClock(clock, 100);
      const value = await read();
      if (value !== before) return { value, events };
    }
    throw new Error(`turnUntilMoved ${name}: ${before.toString(16)} did not move in ${maxEvents} events of ${detents}`);
  }
  /**
   * Turn until `read()` is within `tolerance` of `target`, turning back when it overshoots; returns the value reached and the bursts used.
   * The stock filter's velocity ratchet makes a burst of n events of 4 counts move a value about c n^2 (the events go faster as the burst goes on), so
   * far from the target the burst has the events that the c measured on the last burst predicts, and near it events of 1 count move a unit each.
   * Between bursts the clock runs `SETTLE_MS` so that the velocity has decayed (the filter's tick of 100 ms takes it by a third).
   */
  async function turnTo(
    name: string,
    read: () => Promise<number>,
    target: number,
    { tolerance = 0x40, fine = 0x200, maxBursts = 16, maxEvents = 40 } = {},
  ): Promise<{ value: number; bursts: number; trace: number[] }> {
    const trace = [await read()];
    let c = 0; // the value moved for n^2 events; 0 until measured
    let sent = 0;
    for (let bursts = 0; bursts < maxBursts; bursts++) {
      const value = trace.at(-1)!;
      if (Math.abs(value - target) <= tolerance) return { value, bursts, trace };
      const diff = target - value;
      const dir = diff > 0 ? 1 : -1;
      if (Math.abs(diff) <= fine) {
        sent = Math.min(Math.abs(diff), 300);
        await burst(name, sent, dir);
      } else {
        sent = Math.max(2, Math.min(maxEvents, c > 0 ? Math.floor(Math.sqrt(Math.abs(diff) / c)) : 3));
        await burst(name, sent, dir * 4);
      }
      await waitClock(clock, SETTLE_MS); // the stock value settles after the last event (nothing observable)
      trace.push(await read());
      const moved = Math.abs(trace.at(-1)! - value);
      if (Math.abs(diff) > fine && moved > 0) c = moved / (sent * sent);
    }
    const value = trace.at(-1)!;
    if (Math.abs(value - target) > tolerance)
      throw new Error(`turnTo ${name}: ${target.toString(16)} not reached: ${trace.map((v) => v.toString(16))}`);
    return { value, bursts: maxBursts, trace };
  }
  return { burst, turnUntilMoved, turnTo };
}
