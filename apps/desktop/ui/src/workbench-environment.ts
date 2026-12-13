import { resolveEdition } from '@digi/workbench-core/edition/host-edition.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { WorkbenchShellOptions } from './WorkbenchShell';
import { createDesktopApps, type DesktopApps } from './desktop-app';
import { supportsDevice } from './default-modules-data';
import { createTauriHost } from './host/tauri-host';

export interface WorkbenchEnvironment {
  host: Host;
  apps: DesktopApps;
  options?: WorkbenchShellOptions;
  /** The host could not name its edition: the app runs as the user edition, and tells the user with an error notice once mounted. */
  editionFailure?: Error;
}

/** Async: the edition is asked of the host before the apps exist, so nothing boots before the lists are known. */
export async function createWorkbenchEnvironment(): Promise<WorkbenchEnvironment> {
  const host = createTauriHost();
  const { edition, failure } = await resolveEdition(host, supportsDevice);
  return { host, apps: createDesktopApps(host, edition), editionFailure: failure };
}
