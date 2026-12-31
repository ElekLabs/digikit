// The way back from an update that did not finish: the old system package and the old card files are on the card (update-record.ts) and go back
// by rename, the package first; then one restart. Nothing is uploaded. Safe to run again, from any Workbench.
import type { DkSession } from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import { activateSystemPackage } from '../runtime/activate-system-package.ts';
import type { Activation } from './package-update.ts';
import { readRunning } from './running-package.ts';
import { createUpdateRecord, savedLines } from './update-record.ts';
import { hasWayBack, wayBackMoves } from './update-state.ts';

export interface PackageRestoreInput extends Activation {
  session: DkSession;
}

export async function restorePackage(input: PackageRestoreInput): Promise<{ lines: string[] }> {
  const { session, check, signal } = input;
  const record = createUpdateRecord(session);
  await record.heal();
  const { info } = await readRunning(session);
  const begun = await record.read();
  if (!begun || !hasWayBack(begun, await record.card()))
    throw new Error('There is no old system package on the card. Nothing was changed.');
  const step = () => {
    signal?.throwIfAborted();
    check();
  };
  const moves = wayBackMoves(begun, await record.card());
  step();
  await record.run(moves.package);
  const left: string[] = [];
  for (const file of moves.files) {
    step();
    try {
      await record.run(file.moves);
    } catch (e) {
      signal?.throwIfAborted();
      left.push(`${file.path} (${errorText(e)})`);
    }
  }
  await activateSystemPackage(
    session,
    {
      runtime: info.runtime,
      bytes: new Uint8Array(),
      // the old package ran on this core, so the install rule is not asked
      plan: async ({ moduleSupport: runs }) => [
        'restart',
        ...(runs ? (['wait_for_boot'] as const) : []),
        'confirm_support',
      ],
    },
    input,
  );
  const active = 'The old system package is active again.';
  // the record stays while a file is left, so the way back can be taken again
  if (left.length) {
    const again = `Not put back: ${left.join(', ')}. Press Put Old System Package Back again.`;
    return { lines: [active, again, ...savedLines(record)] };
  }
  await record.clear();
  return { lines: [active, ...savedLines(record)] };
}
