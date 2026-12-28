// A clock the test moves, for the MIDI stream's knob rate and its wait for the receiver.
import type { Clock } from '../src/midi/midi-stream.ts';

export function fakeClock() {
  let at = 0;
  let timers: { due: number; run(): void }[] = [];
  const clock: Clock = {
    now: () => at,
    later(run, ms) {
      const timer = { due: at + ms, run };
      timers.push(timer);
      return () => {
        timers = timers.filter((t) => t !== timer);
      };
    },
  };
  const advance = async (ms: number) => {
    at += ms;
    const due = timers.filter((t) => t.due <= at);
    timers = timers.filter((t) => t.due > at);
    due.forEach((t) => t.run());
    await settle();
  };
  return { clock, advance };
}

/** Let the sends that are under way finish: they await only promises. */
export const settle = async () => {
  for (let i = 0; i < 50; i++) await Promise.resolve();
};
