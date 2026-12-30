import { resolveEdition } from '@digi/workbench-core/edition/host-edition.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { WorkbenchShellOptions } from '../WorkbenchShell';
import { createDesktopApps, type DesktopApps } from '../desktop-app';
import { supportsDevice } from '../modules/default-modules-data';
import { createTauriHost } from '../host/tauri-host';

export interface WorkbenchEnvironment {
  host: Host;
  apps: DesktopApps;
  options?: WorkbenchShellOptions;
}

/** Async: the edition is asked of the host before the apps exist, so nothing boots before the lists are known. */
export async function createWorkbenchEnvironment(): Promise<WorkbenchEnvironment> {
  const host = createTauriHost({
    // built into the app (report/build.ts); loaded when an export asks for it
    reportPage: async () => (await import('virtual:dsp-report-page')).default,
  });
  const { edition, failure } = await resolveEdition(host, supportsDevice);
  return { host, apps: createDesktopApps(host, edition), options: { editionFailure: failure } };
}
