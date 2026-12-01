// What the app does when it starts, as one pure decision. Every run is a workspace session: a firmware on the command line makes a new
// unsaved one (a command-line card seeds it); otherwise "Auto-load firmware" reopens the last session, or only selects its device when the
// session's target is one (no emulator starts); otherwise the app is idle.
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import type { SavedSession } from '@digi/workbench-core/host/session.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

export type StartupPlan =
  | { kind: 'idle' }
  | { kind: 'new-unsaved'; firmware: string; card?: string; runtime?: boolean }
  | { kind: 'open'; session: SavedSession }
  | { kind: 'select-device'; target: Target; session: SavedSession };

export function startupPlan(
  launch: Pick<EmuLaunch, 'syx' | 'card' | 'runtime'>,
  prefs: { loadOnStart: boolean },
  last: SavedSession | undefined,
): StartupPlan {
  if (launch.syx) {
    return {
      kind: 'new-unsaved',
      firmware: launch.syx,
      ...(launch.card ? { card: launch.card } : {}),
      ...(launch.runtime === null || launch.runtime === undefined ? {} : { runtime: launch.runtime }),
    };
  }
  if (!prefs.loadOnStart || !last) return { kind: 'idle' };
  const { target } = last.document;
  if (target.kind === 'device')
    return { kind: 'select-device', target: { kind: 'midi', port: target.port }, session: last };
  return { kind: 'open', session: last };
}
