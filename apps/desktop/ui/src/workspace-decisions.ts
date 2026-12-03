// The decisions of the workspace around its target, as pure functions: what the document records when the app's target changes, what Save
// and Close do, what a connected device does to the document. workspace.ts runs them; the tests read them without a host.
import type {
  WorkspaceDocument,
  WorkspaceLastSeen,
  WorkspaceRecoveryOffer,
  WorkspaceTargetKind,
} from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

/** The document's target kind of the app's target (the site's `none` is the emulator's side, as before). */
export const targetKindOf = (target: Target): WorkspaceTargetKind => (target.kind === 'midi' ? 'hardware' : 'emulator');

export interface TargetWrite {
  kind: WorkspaceTargetKind;
  port?: string;
}

/**
 * What the document records when the user selects `target` (`deviceId`: the device on its port, once known). Nothing when the document
 * has it already, when a device is not identified yet or is another model than the workspace's (this runs again when it is), or when the emulator is asked of a workspace that has
 * none. Both sections stay in the document: a switch back finds the settings of that side as they were.
 */
export function targetWrite(
  doc: WorkspaceDocument,
  target: Target,
  deviceId: string | undefined,
): TargetWrite | undefined {
  if (target.kind === 'midi' && !deviceId) return undefined;
  const kind = targetKindOf(target);
  if (kind === 'emulator') return doc.emulator && doc.target !== 'emulator' ? { kind } : undefined;
  // a device of another model is never recorded as this workspace's (the Target menu warns instead)
  if (deviceId !== doc.device) return undefined;
  const port = (target as { port: string }).port;
  return doc.target === 'hardware' && doc.hardware?.port === port ? undefined : { kind, port };
}

/**
 * What Save writes besides the document. The emulator card is saved when one is mounted, whatever the target (a switch to hardware leaves
 * the emulator and its card as they are); the running state is saved with it only while the emulator runs.
 */
export function saveScope(state: { mounted: boolean; emulatorRunning: boolean }): { card: boolean; resume: boolean } {
  return { card: state.mounted, resume: state.mounted && state.emulatorRunning };
}

/**
 * Whether closing, quitting or switching away from the workspace asks first. The unsaved slot never asks: it is written when it is left.
 * Any other workspace asks when its card is mounted (the live card may differ from the checkpoint) or its document has changes.
 */
export function closeAsks(state: { mounted: boolean; slot: boolean; changed: boolean }): boolean {
  return !state.slot && (state.mounted || state.changed);
}

/** What the user is about to do that leaves the open workspace. */
export type LeaveAction = 'close' | 'quit' | 'open' | 'replace';

const GERUND: Record<LeaveAction, string> = {
  close: 'closing',
  quit: 'quitting',
  open: 'opening another workspace',
  replace: 'replacing it',
};

/** The question of a leave: Save, Don't Save, or Cancel, with the action named. None when the leave asks nothing. */
export function closePrompt(
  state: { mounted: boolean; slot: boolean; changed: boolean; name: string },
  action: LeaveAction,
): { message: string; save: string; discard: string } | undefined {
  if (!closeAsks(state)) return undefined;
  return {
    message: `Save the changes to ${state.name} before ${GERUND[action]}? They are lost if you do not save.`,
    save: 'Save',
    discard: "Don't Save",
  };
}

/** The question when the writes that run do not end in time: leave without them, keep waiting, or (Cancel) stay. */
export function slowPrompt(action: LeaveAction): { message: string; leave: string; wait: string } {
  const leave: Record<LeaveAction, string> = {
    close: 'Close Anyway',
    quit: 'Quit Anyway',
    open: 'Leave Anyway',
    replace: 'Leave Anyway',
  };
  return { message: 'Saving is taking too long.', leave: leave[action], wait: 'Keep Waiting' };
}

/** The user's answer to the question. */
export type LeaveChoice = 'save' | 'discard' | 'cancel';

/**
 * What the answer does: whether the workspace is left, and whether its working folder (the unsaved changes) is deleted. Save leaves only when
 * the save worked, so a failed save loses nothing; Don't Save leaves and deletes; Cancel stays.
 */
export function leaveVerdict(choice: LeaveChoice, saved: boolean): { leave: boolean; discardWorking: boolean } {
  if (choice === 'discard') return { leave: true, discardWorking: true };
  return { leave: choice === 'save' && saved, discardWorking: false };
}

/**
 * What to do with the work the open reported in the workspace's working folder: offer it (it is newer than the saved folder), delete it (it
 * is older: the folder was saved since), or nothing (there is none). The open reports it only when its document differs from the folder's.
 */
export function recoveryOffer(found: WorkspaceRecoveryOffer | undefined): 'offer' | 'discard' | 'none' {
  if (!found) return 'none';
  return found.recoveredMs > found.savedMs ? 'offer' : 'discard';
}

/** The warning of the Target menu when the connected device is another model than the workspace's. */
export function modelWarning(
  doc: WorkspaceDocument | undefined,
  connectedModel: string | undefined,
): string | undefined {
  if (!doc || !connectedModel || connectedModel === doc.device) return undefined;
  return `Workspace is for ${doc.device.toUpperCase()}.`;
}

/** What a device shows (`identifyDevice`, INFO). */
export interface HardwareFacts {
  model: string;
  os?: string;
  runtime?: string;
  imageId?: string;
}

/** The last-seen record of a device read now (only while the workspace's target is the device): nothing to write when it says what the document has (only the time differs). */
export function lastSeenWrite(doc: WorkspaceDocument, facts: HardwareFacts, now: Date): WorkspaceLastSeen | undefined {
  if (doc.target !== 'hardware' || facts.model !== doc.device || !doc.hardware) return undefined;
  const seen = doc.hardware.lastSeen;
  const os = facts.os ?? 'unknown';
  if (seen && seen.os === os && seen.runtime === facts.runtime && seen.imageId === facts.imageId) return undefined;
  return {
    os,
    ...(facts.runtime && { runtime: facts.runtime }),
    ...(facts.imageId && { imageId: facts.imageId }),
    at: now.toISOString(),
  };
}

/** The Target menu's detail of the workspace's device: what it showed last. */
export function lastSeenText(seen: WorkspaceLastSeen | undefined): string | undefined {
  if (!seen) return undefined;
  return (
    [seen.os === 'unknown' ? undefined : `OS ${seen.os}`, seen.runtime && `Runtime ${seen.runtime}`]
      .filter(Boolean)
      .join(' · ') || undefined
  );
}
