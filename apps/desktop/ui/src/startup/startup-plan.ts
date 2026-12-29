// What the app does when it starts, as one pure decision. Every run is a workspace: a firmware on the command line makes a new
// unsaved one (a command-line card seeds it); otherwise the last workspace opens (only its device is selected when its target is one),
// or the unsaved workspace (the slot) when there is none. Which workspace opens never depends on "Start emulator when the app opens"; whether its
// emulator boots does. The app always has a workspace open.
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

export type StartupPlan =
  | { kind: 'open-slot' }
  | { kind: 'new-unsaved'; firmware: string; card?: string; runtime?: boolean }
  | { kind: 'open'; workspace: SavedWorkspace; boot: boolean }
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
  if (!last) return { kind: 'open-slot' };
  const { target, hardware } = last.document;
  if (target === 'hardware' && hardware)
    return { kind: 'select-device', target: { kind: 'midi', port: hardware.port }, workspace: last };
  return { kind: 'open', workspace: last, boot: prefs.loadOnStart };
}
