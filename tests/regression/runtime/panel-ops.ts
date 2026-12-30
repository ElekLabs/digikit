import { encoder } from '@digi/test-support';
import { type Session } from '@digi/test-support/device';
import { SETTLE, type Rt } from './panel-waits.ts';

/** Turn an encoder (Python `do_turn` + `run_ms`). */
export async function panelTurn(rt: Rt, enc: string, by: number, ms: number) {
  await rt.session.client.inputTurn(encoder(enc), by);
  await rt.ui.wait({ ms: 10 + ms, why: SETTLE });
}

/** Hold or release a key (Python `emu.button`). */
export const panelKey = (session: Session, key: string, down: boolean) =>
  session.client.inputButton(session.key(key), down);
