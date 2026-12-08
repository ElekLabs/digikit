// The runner's `param` of a session: `set-param` through the shared `ParamSetter` (turns of the remote module, the parameter observer's read-back).
import type { Clock, DkSession, ParameterKey, RuntimeEvents } from '@digi/dk-session';
import { withParameterObserver } from '@digi/dk-session';
import { ParamSetter } from '../audition/param-setter.ts';
import { sessionParamPort } from '../audition/session-param-port.ts';
import type { Op } from './steps.ts';

type SetParam = Extract<Op, { op: 'set-param' }>;

export function sessionParam(
  session: Pick<DkSession, 'info' | 'parameterObserver' | 'remoteTurnOnce'> &
    Parameters<typeof withParameterObserver>[0],
  events: Pick<RuntimeEvents, 'listen' | 'tryUntil'>,
  clock: Clock,
  /** The observer key of a step: its `word`, or its named `watch` on the device's firmware. */
  keyOf: (o: SetParam) => ParameterKey,
  /** The encoder number of a name (`ENC B`) or number. */
  encoderOf: (encoder: string | number) => number,
  /** The run's abort, and its guard (the target changed): both required, a step must not outlive its run. */
  guard: { signal: AbortSignal; check: () => void },
): (o: SetParam) => Promise<number> {
  return (o) => {
    const key = keyOf(o);
    const name = `Track ${o.track} ${o.watch ?? `Sound word ${o.word}`}`;
    return withParameterObserver(session, events, key, (_raw, generation) =>
      new ParamSetter(
        sessionParamPort(session, events, key, name, () => generation, clock, guard.check),
        {
          encoder: encoderOf(o.encoder),
          value: (raw) => raw >> o.shift,
          name,
          hint: 'Check that the panel is on the encoder’s page.',
          check: guard.check,
        },
      ).set(o.value, guard.signal),
    );
  };
}
