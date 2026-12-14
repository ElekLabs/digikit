import { peekedWord } from './guest-memory.ts';
import { type Session } from './device/session.ts';

/** One CF word of the guest at `address` (a running session); throws when it is unmapped. The session's watchdog is the only judge of a stalled reply. */
export const word = (session: Pick<Session, 'client'>, address: number): Promise<number> =>
  peekedWord((at) => session.client.memPeek(at), address);
