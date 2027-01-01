// The panel of a stepped session: the guest takes input only while the emulator steps, so each key goes with the time that it needs.
import { MS } from '@digi/test-support';
import type { Session } from '@digi/test-support/device';

export const wait = (session: Session, ms: number) => session.client.step(ms * MS);
export async function tap(session: Session, key: string, ms = 500) {
  await session.client.inputTap(session.key(key), 50 * MS);
  await wait(session, ms);
}
export async function hold(session: Session, key: string, down: boolean, ms = 50) {
  await session.client.inputButton(session.key(key), down);
  await wait(session, ms);
}
