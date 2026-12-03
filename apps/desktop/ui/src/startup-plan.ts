// What the app does when it starts, as one pure decision. Every run is a workspace workspace: a firmware on the command line makes a new
// unsaved one (a command-line card seeds it); otherwise "Auto-load firmware" reopens the last workspace, or only selects its device when the
// workspace's target is one (no emulator starts); otherwise the app is idle.
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

export type StartupPlan =
  | { kind: 'idle' }
  | { kind: 'new-unsaved'; firmware: string; card?: string; runtime?: boolean }
  | { kind: 'open'; workspace: SavedWorkspace }
  | { kind: 'select-device'; target: Target; workspace: SavedWorkspace };

export function startupPlan(
  launch: Pick<EmuLaunch, 'syx' | 'card' | 'runtime'>,
  prefs: { loadOnStart: boolean },
  last: SavedWorkspace | undefined,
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
  const { target, hardware } = last.document;
  if (target === 'hardware' && hardware)
    return { kind: 'select-device', target: { kind: 'midi', port: hardware.port }, workspace: last };
  return { kind: 'open', workspace: last };
}
