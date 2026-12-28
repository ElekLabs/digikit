// What the session shows the UI beyond its commands: the notices it raises (a start that failed, the recovery offer, why the workspace started
// cold, through the app's one notices owner), the draft dialog, the workspace the DSP page reads, and whether the app is quitting.
import { batch, createEffect, createSignal } from 'solid-js';
import type { SavedWorkspace, WorkspaceRecoveryOffer } from '@digi/workbench-core/host/workspace.ts';
import type { ColdNotice } from '../emulator/resume';
import type { NoticeAction, Notices } from '../notices/notices';
import type { WorkspaceFailure } from '../workspace/workspace-failure';

const CHECKPOINT_DROPPED = 'Checkpoint not found. The next start is a cold boot.';

/** The keys of the session's notices: each is one at a time. */
export const NOTICE = {
  failure: 'workspace.failure',
  recovery: 'workspace.recovery',
  warning: 'workspace.warning',
  cold: 'workspace.cold',
  restoreOff: 'workspace.restore-off',
} as const;

export function createSessionView(options: {
  notices: Notices;
  /** What a failure the user can act on offers (the session's commands). */
  failureActions(action: WorkspaceFailure['action']): NoticeAction[];
  recoveryActions(): NoticeAction[];
  /** What the notice of a start that the setting made cold offers: turning Restore checkpoint on. */
  restoreActions(): NoticeAction[];
  /** The open workspace's Restore checkpoint setting. */
  restoreOn(): boolean | undefined;
}) {
  const { notices } = options;
  const [dspWorkspace, setDspWorkspace] = createSignal<SavedWorkspace>();
  /** What the open said about a checkpoint it dropped: it stays the note until a start gives a reason of its own. */
  let droppedNote: string | undefined;
  const say = (key: string, text: string | undefined) =>
    text ? notices.post({ key, tone: 'info', text }) : notices.clear(key);
  // turned on, from the notice or from the menu: the notice of the setting is over
  createEffect(() => {
    if (options.restoreOn()) notices.clear(NOTICE.restoreOff);
  });

  return {
    dspWorkspace,
    /** A start or a save failed (`cause`: the error the job or executor writes to the Log), or the failure is over. */
    fail(failure: WorkspaceFailure | undefined, cause?: unknown) {
      if (!failure) return notices.clear(NOTICE.failure);
      notices.post(
        { key: NOTICE.failure, tone: 'error', text: failure.message, actions: options.failureActions(failure.action) },
        cause,
      );
    },
    /** Something did not happen as asked: shown until another workspace opens. */
    warn(text: string) {
      notices.post({ key: NOTICE.warning, tone: 'warn', text });
    },
    /** The work found in the working folder is offered, or the offer is taken or dropped. */
    offerRecovery(offer: WorkspaceRecoveryOffer | undefined) {
      if (!offer) return notices.clear(NOTICE.recovery);
      notices.post({
        key: NOTICE.recovery,
        tone: 'info',
        text: 'This workspace has unsaved changes from last time.',
        actions: options.recoveryActions(),
      });
    },
    /** A start says why it began cold (none: the open's own note, if it had one). */
    coldNotice(notice: ColdNotice | undefined) {
      if (notice?.turnOn) {
        say(NOTICE.cold, droppedNote);
        notices.post({
          key: NOTICE.restoreOff,
          tone: 'info',
          text: notice.text,
          actions: options.restoreActions(),
        });
      } else {
        notices.clear(NOTICE.restoreOff);
        say(NOTICE.cold, notice?.text ?? droppedNote);
      }
    },
    /** A workspace is the open one: the notices of the one before it go. */
    opened(workspace: SavedWorkspace) {
      batch(() => {
        setDspWorkspace(workspace);
        notices.clear(NOTICE.recovery);
        notices.clear(NOTICE.warning);
        notices.clear(NOTICE.restoreOff);
        droppedNote = workspace.checkpointDropped ? CHECKPOINT_DROPPED : undefined;
        say(NOTICE.cold, droppedNote);
      });
    },
  };
}

export type SessionView = ReturnType<typeof createSessionView>;
