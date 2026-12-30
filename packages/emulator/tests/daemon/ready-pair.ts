import path from 'node:path';
import { expect } from 'vitest';
import type { Session } from '@digi/test-support/device';
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { cardOverlay, linkCard } from '@digi/regression/runtime/write-safety.ts';

/**
 * The kit of the controller contract files: a card of its own (the daemon may save beside the image) and a paused load of it at the ready
 * point by the start the caller names, so that two starts of the same card can be compared state for state.
 */

/** One emulated second of the ColdFire (130 M instructions at the base rate): the run after the ready point that the comparisons make. */
export const SECOND = 130_000_000;

/** A card of its own on a module store with the spec's modules (default none), in the run directory of the rig's daemon. */
export async function ownCard(
  h: CardRig,
  name = 'contract-card',
  spec: { modules: { name: string; file: string }[]; selection: string[] } = { modules: [], selection: [] },
): Promise<string> {
  const base = await h.card({ ...spec, stableBlocks: 300 });
  return linkCard(base, path.join(h.runtime.session.runDir, name), cardOverlay(base));
}

export interface Reached {
  start_used: string;
  cache_hit: boolean;
  icount: number;
  digest: string;
}

/** `state.digest` without the instruction-path counters: the state the guest can see (`arch`). */
export async function digest(session: Session): Promise<string> {
  return (await rpc<{ digest: string }>(session, 'state.digest', { arch: true })).digest;
}

/**
 * Load the card by `start` (`cold` boots, `snapshot` restores and refuses to boot) and stop paused at ready. `autoNo`: the daemon presses NO at ready, as
 * for a user.
 */
export async function reach(
  session: Session,
  card: string,
  start: 'cold' | 'snapshot',
  autoNo = false,
): Promise<Reached> {
  const prepared = session.preparedRuntimeImage;
  expect(prepared, 'a prepared runtime image').toBeDefined();
  await rpc(session, 'run.mode', { mode: 'paused' });
  const load = await session.client.firmwareLoad({
    syx: prepared!.syx,
    card,
    base_sha256: prepared!.baseSha256,
    replace: false,
    force: true,
    start,
    auto_no: autoNo,
  });
  await rpc(session, 'run.mode', { mode: 'paused' });
  const status = await session.status();
  expect(status.cf.ready, `${start}: the load ends at ready`).toBe(true);
  return {
    start_used: String(load.start_used),
    cache_hit: load.cache_hit === true,
    icount: Number(status.cf.icount),
    digest: await digest(session),
  };
}

/** Run `instructions` on the paused daemon in the controller's own chunks. */
export async function run(session: Session, instructions: number): Promise<void> {
  for (let left = instructions; left > 0; left -= 10_000_000)
    await rpc(session, 'step', { instructions: Math.min(left, 10_000_000) });
}
