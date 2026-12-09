import { describeSafeBoot, type DkBootReport } from '@digi/dk-session';

/** What a dev boot does with the boot state INFO reports. */
export type SafeBootAction =
  | { action: 'continue' }
  /** The system package was missing or refused: nothing works until it is rebuilt, so the daemon ends. */
  | { action: 'fail-stop'; message: string }
  /** Any other safe level: the daemon stays so the safe screen and the log can be inspected. */
  | { action: 'fail-keep'; message: string };

export function safeBootAction(device: string, info: { safe_mode: boolean; boot?: DkBootReport }): SafeBootAction {
  const safe = describeSafeBoot(info);
  if (!safe) return { action: 'continue' };
  if (safe.packageFault)
    return {
      action: 'fail-stop',
      message:
        `${device}: the runtime booted core-only (${safe.summary}): its system package was missing or refused ` +
        '(resident major or SVC ABI differs from the runtime). Run `pnpm nx:pilot run core/runtime:package`, then repeat.',
    };
  return { action: 'fail-keep', message: `${device}: emulator booted in safe mode (reason: ${safe.summary})` };
}
