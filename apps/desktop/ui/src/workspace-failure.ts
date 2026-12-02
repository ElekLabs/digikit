/** A failed start the user can act on: the Notice offers the action. Other failures are only in the Log. */
export interface WorkspaceFailure {
  message: string;
  /** `locate-firmware`: the workspace's firmware file is gone; `show-log`: anything else the Log explains. */
  action: 'locate-firmware' | 'show-log';
}

/** The host's refusal when the pinned firmware file cannot be read (workspace/commands.rs). */
const FIRMWARE_MISSING = /^firmware not found/i;

export function startFailure(error: unknown): WorkspaceFailure {
  const message = error instanceof Error ? error.message : String(error);
  return { message, action: FIRMWARE_MISSING.test(message) ? 'locate-firmware' : 'show-log' };
}
