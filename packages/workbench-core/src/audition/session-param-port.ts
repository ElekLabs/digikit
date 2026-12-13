// The `ParamSetterPort` of a `DkSession`: REMOTE_TURN for the turns and the parameter observer for the read-back and the VALUE_CHANGED events.
import {
  matchesParameterChange,
  waitClock,
  type Clock,
  type DkSession,
  type ParameterKey,
  type RuntimeEvents,
} from '@digi/dk-session';
import type { ParamSetterPort } from './param-setter.ts';

export function sessionParamPort(
  session: Pick<DkSession, 'parameterObserver' | 'remoteTurnOnce'>,
  events: Pick<RuntimeEvents, 'tryUntil'>,
  key: ParameterKey,
  /** Names the parameter in errors (`FX send`). */
  label: string,
  /** The observer's generation, read at each use (a swap of the observer gives a new one). */
  generation: () => number,
  clock: Clock,
  /** Throws to stop; called while waiting for the firmware's change report. */
  check: () => void = () => {},
): ParamSetterPort {
  return {
    turn: (encoder, detents, signal) => session.remoteTurnOnce(encoder, detents, { signal, ms: 2000 }),
    async read() {
      const current = await session.parameterObserver();
      if (current.generation !== generation() || current.value === undefined)
        throw new Error(`${label} observation stopped. Recheck the selected target.`);
      return current.value;
    },
    async changed(from, direction) {
      await events.tryUntil(
        'VALUE_CHANGED',
        (event) => {
          check();
          return matchesParameterChange(
            event,
            key,
            generation(),
            (next, old) => old === from && Math.sign(next - old) === direction,
          );
        },
        { withinMs: 500 },
      );
    },
    settle: () => waitClock(clock, 75, { stalledPolls: 80 }),
  };
}
