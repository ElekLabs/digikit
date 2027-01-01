// The way back from an update: the old system package and the old card files are on the card (update-record.ts) and go back by rename, the
// package first; then one restart. Nothing is uploaded. What happened since is said first, before any write (way-back-warnings.ts). Safe to run
// again, from any Workbench.
import type { DkSession } from '@digi/dk-session';
import { errorText } from '@digi/error-text';
import { activateSystemPackage } from '../runtime/activate-system-package.ts';
import { notLoadedText } from '../transfer/boot-selection.ts';
import { settledLoads, type Activation } from './package-update.ts';
import { readRunning } from './running-package.ts';
import { createUpdateRecord, savedLines } from './update-record.ts';
import { givesBack, hasWayBack, standing, wayBackMoves } from './update-state.ts';
import { wayBackWarnings } from './way-back-warnings.ts';

export interface PackageRestoreInput extends Activation {
  session: DkSession;
  /** The user has read these and says to put it back all the same. Without an answer nothing is changed. */
  proceed?: (warnings: string[]) => Promise<boolean>;
}

export interface PackageRestoreResult {
  /** For a person. */
  lines: string[];
  /** Nothing was changed: what the user has to read first. */
  warnings?: string[];
}

export async function restorePackage(input: PackageRestoreInput): Promise<PackageRestoreResult> {
  const { session, check, signal } = input;
  const record = createUpdateRecord(session);
  const { info, running } = await readRunning(session);
  // reads only, until the user has said yes
  const now = await record.card();
  const held = standing(await record.read(), now);
  if (!held || !hasWayBack(held, now))
    throw new Error('There is no old system package on the card. Nothing was changed.');
  const warnings = wayBackWarnings(held, await session.list(), running);
  if (warnings.length && !(await input.proceed?.(warnings)))
    return { lines: [...warnings, 'The old system package was not put back.'], warnings };
  await record.heal();
  await record.goingBack();
  const begun = (await record.read())!;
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
  const states = await settledLoads(session);
  const failed = states && notLoadedText(states);
  const active = ['The old system package is active again.', ...(failed ? [failed] : [])];
  // the record stays while a file is left, so the way back can be taken again
  if (left.length) {
    const again = `Not put back: ${left.join(', ')}. Press Put Old System Package Back again.`;
    return { lines: [...active, again, ...savedLines(record)] };
  }
  if (givesBack(begun, await record.card())) await record.abandon();
  else await record.clear();
  return { lines: [...active, ...savedLines(record)] };
}
