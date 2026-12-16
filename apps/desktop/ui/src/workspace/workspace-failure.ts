import { WorkspaceMountError } from '@digi/workbench-core/host/workspace.ts';

/** A failed start or save, as a notice: its message and the action the user can take. */
export interface WorkspaceFailure {
  message: string;
  /**
   * `locate-firmware`: the workspace's firmware file is gone; `use-current-firmware`: the patched image changed since the save (the action
   * drops the image pin and starts); none: the Log explains it (every error notice offers Show Log).
   */
  action?: 'locate-firmware' | 'use-current-firmware';
}

/** The start was refused by the load; `reason` is the controller's text (what the Log has in full). */
export class StartRefused extends Error {
  readonly reason: string | undefined;

  constructor(reason: string | undefined) {
    super('Start failed. See the Log.');
    this.reason = reason;
  }
}

/** Whether the load refused the start because the patched image is not the one the workspace pinned. */
export function imageChanged(reason: string | undefined): boolean {
  return !!reason && /patched image differs/.test(reason);
}

/**
 * What a start does when the load refuses it. The unsaved workspace follows the current build, so a changed image drops its pin and starts
 * again (the checkpoint of the old image is refused by the controller: a cold boot). A saved workspace keeps its pin and offers the action.
 */
export function onRefusedStart(
  reason: string | undefined,
  follows: boolean,
): 'retry-unpinned' | 'offer-current' | 'fail' {
  if (!imageChanged(reason)) return 'fail';
  return follows ? 'retry-unpinned' : 'offer-current';
}

export function startFailure(error: unknown): WorkspaceFailure {
  if (error instanceof StartRefused) {
    if (imageChanged(error.reason))
      return { message: 'Firmware changed since this workspace was saved.', action: 'use-current-firmware' };
    return { message: `Start failed.${shortReason(error.reason)}` };
  }
  const message = error instanceof Error ? error.message : String(error);
  return error instanceof WorkspaceMountError && error.kind === 'firmware-missing'
    ? { message, action: 'locate-firmware' }
    : { message };
}

/** The reason as a sentence when it is short; the Log has all of it. */
function shortReason(reason: string | undefined): string {
  const text = reason?.trim() ?? '';
  return text.length > 0 && text.length <= 80 ? ` ${text.replace(/\.?$/, '.')}` : ' See the Log.';
}

/** A failed save: one short sentence, with the reason when it is short (the Log has all of it). */
export function saveFailure(error: unknown): WorkspaceFailure {
  const short = shortReason(error instanceof Error ? error.message : String(error)).replace(' See the Log.', '');
  return { message: `Workspace not saved.${short}` };
}
