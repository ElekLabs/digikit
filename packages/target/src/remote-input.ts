import type { Clock } from '@digi/dk-session';
import { hold } from './hold.ts';
import type { Input, Key, KeyNames, SendOptions } from './input.ts';

/** The part of `DkSession` the remote path calls. */
export interface RemotePort {
  remoteKey(code: number, down: boolean, quick?: { signal: AbortSignal; ms?: number }): Promise<unknown>;
  remoteTurnOnce(encoder: number, delta: number, quick?: { signal: AbortSignal; ms?: number }): Promise<number>;
}

const quick = (o?: SendOptions) => (o?.signal ? { signal: o.signal, ms: o.ms } : undefined);

/** digikit/remote: `Input.remote`. */
export function remoteInput(session: RemotePort, clock: Clock, keys: KeyNames, { stalledPolls }: { stalledPolls?: number }): Input {
  const press = async (key: Key, down: boolean, o?: SendOptions) => {
    await session.remoteKey(keys.button(key), down, quick(o));
  };
  return {
    name: 'remote',
    button: press,
    // the options go with the press; the release is plain, so an aborted press can still release
    tap: (key, holdMs, o) => hold((down, first) => press(key, down, first ? o : undefined), clock, holdMs, stalledPolls),
    async turn(enc, detents, o) {
      await session.remoteTurnOnce(keys.encoder(enc), detents, quick(o));
    },
  };
}
