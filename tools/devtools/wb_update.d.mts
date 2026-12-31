import type { DkSession } from '@digi/dk-session';

/** `wb transfer update` (wb_update.mjs); returns the exit code. */
export function updateCommand(given: {
  host: unknown;
  root: string;
  session: DkSession;
  opts: { back?: boolean; removeOld?: boolean; again?: boolean; library?: string; format?: string };
  fail: (message: string, code?: number) => never;
}): Promise<number>;
