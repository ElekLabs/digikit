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

/** A failed save: one short sentence, with the reason when it is short (the Log has all of it). */
export function saveFailure(error: unknown): WorkspaceFailure {
  const reason = (error instanceof Error ? error.message : String(error)).trim();
  const short = reason.length > 0 && reason.length <= 80 ? ` ${reason.replace(/\.?$/, '.')}` : '';
  return { message: `Workspace not saved.${short}`, action: 'show-log' };
}
