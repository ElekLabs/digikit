import { WorkspaceMountError } from '@digi/workbench-core/host/workspace.ts';

/** A failed start the user can act on: the Notice offers the action. Other failures are only in the Log. */
export interface WorkspaceFailure {
  message: string;
  /** `locate-firmware`: the workspace's firmware file is gone; `show-log`: anything else the Log explains. */
  action: 'locate-firmware' | 'show-log';
}

export function startFailure(error: unknown): WorkspaceFailure {
  const message = error instanceof Error ? error.message : String(error);
  return {
    message,
    action: error instanceof WorkspaceMountError && error.kind === 'firmware-missing' ? 'locate-firmware' : 'show-log',
  };
}
