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
   * One event of `detents` at a time until `done(read())` holds, for a readback that is not a number moving (a drawn readout, say); the same settle
   * of 100 ms after each event as `turnUntilMoved`. Returns the value read and the events it took.
   */
  async function turnUntil<T>(
    name: string,
    read: () => Promise<T>,
    done: (value: T) => boolean,
    detents = 4,
    { maxEvents = 16 } = {},
  ): Promise<{ value: T; events: number }> {
    for (let events = 1; events <= maxEvents; events++) {
      await burst(name, 1, detents);
      await waitClock(clock, 100);
      const value = await read();
      if (done(value)) return { value, events };
    }
    throw new Error(`turnUntil ${name}: the readback did not reach its state in ${maxEvents} events of ${detents}`);
  }
  /**
   * Turn until `read()` is within `tolerance` of `target` (the caller derives it from what it measures: one count's step of the value, say), turning back when it overshoots; returns the value reached and the bursts used.
   * What a burst moves depends on the filter's state (finding 201): the first counts after rest are swallowed, the velocity ratchet makes the distance grow faster
   * than the events, and events of one count ratchet little. So the loop does not predict a distance: far from the target it sends events of 4 counts, near it
   * events of 1 count, and it scales the events of a burst by what the last burst of that size moved (doubling while one moved almost nothing, at most doubling or
   * halving otherwise, and a little under what the move predicts), then reads the value again. Between bursts the clock runs `SETTLE_MS` so that the velocity has
   * decayed (the filter's tick of 100 ms takes it by a third).
   */
  async function turnTo(
    name: string,
    read: () => Promise<number>,
    target: number,
    {
      tolerance,
      fine = 0x200,
      maxBursts = 40,
      maxEvents = 300,
    }: { tolerance: number; fine?: number; maxBursts?: number; maxEvents?: number },
  ): Promise<{ value: number; bursts: number; trace: number[] }> {
    const trace = [await read()];
    const events = { coarse: 3, fine: 8 }; // the events of the next burst, by size
    for (let bursts = 0; bursts < maxBursts; bursts++) {
      const value = trace.at(-1)!;
      if (Math.abs(value - target) <= tolerance) return { value, bursts, trace };
      const dir = target > value ? 1 : -1;
      const size = Math.abs(target - value) > fine ? 'coarse' : 'fine';
      const sent = events[size];
      await burst(name, sent, dir * (size === 'coarse' ? 4 : 1));
      await waitClock(clock, SETTLE_MS); // the stock value settles after the last event (nothing observable)
      const next = await read();
      trace.push(next);
      const progress = (next - value) * dir; // negative when it overshot and the burst ended on the other side
      const left = Math.abs(target - next);
      const scale = progress >= 8 ? Math.min(2, Math.max(0.5, 0.8 * Math.sqrt(left / progress))) : 2;
      events[size] = Math.min(maxEvents, Math.max(1, Math.round(sent * scale)));
    }
    const value = trace.at(-1)!;
    if (Math.abs(value - target) > tolerance)
      throw new Error(`turnTo ${name}: ${target.toString(16)} not reached: ${trace.map((v) => v.toString(16))}`);
    return { value, bursts: maxBursts, trace };
  }
  return { burst, turnUntilMoved, turnUntil, turnTo };
}
