// What the Transfer page offers for the system package, and why.
import { fileHashHex, type DkSession } from '@digi/dk-session';
import type { SystemPackage } from '../runtime/activate-system-package.ts';
import { packageNotCurrent } from '../runtime/system-package.ts';
import { readRunning } from './running-package.ts';
import { createUpdateRecord } from './update-record.ts';
import { choices, standing } from './update-state.ts';

export interface PackageOffer {
  /**
   * Why Install System Package is offered; absent when it is not.
   * `no-support`: no package runs. `incomplete`: an update has begun, or the card's package is not the running one. `other`: the card holds another
   * package than this Workbench brings.
   */
  install?: 'no-support' | 'incomplete' | 'other';
  /** Put Old System Package Back: the old package of an open or complete update is on the card. */
  back: boolean;
  /** Remove Old Files: another package than the old one runs, and the user can keep it. */
  remove: boolean;
  /** The update is complete: the old files are kept, and nothing is wrong. */
  complete?: true;
  /** The package on the card did not start last time. */
  failed?: true;
}

/** What the page says for an offer; undefined when there is nothing to offer. */
export function offerNotice({ install, back, remove, complete }: Partial<PackageOffer>) {
  if (!install && !back && !remove) return undefined;
  return {
    /** A complete update with its old files kept: a quiet line, not a fault. */
    quiet: !install && !!complete,
    /** The words when Install System Package is not offered. */
    kept: complete ? 'The old system package is on the card.' : 'The old files are still on the card.',
  };
}

export async function packageOffer(session: DkSession, pkg: Pick<SystemPackage, 'bytes'>): Promise<PackageOffer> {
  const record = createUpdateRecord(session);
  const { info, running } = await readRunning(session);
  const card = await record.card();
  const { complete, incomplete, back, remove, failed } = choices(standing(await record.read(), card), card, running);
  const other = await packageNotCurrent(session, info, pkg);
  const notRunning = !other && running.hash !== fileHashHex(pkg.bytes);
  const install = !running.support
    ? 'no-support'
    : incomplete || notRunning
      ? 'incomplete'
      : other
        ? 'other'
        : undefined;
  return { install, back, remove, ...(complete && { complete }), ...(failed && { failed }) };
}
