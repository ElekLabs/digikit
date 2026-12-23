// What the session shows the UI beyond its commands: the notices it raises (a start that failed, the recovery offer, why the workspace started
// cold, through the app's one notices owner), the draft dialog, the workspace the DSP page reads, and whether the app is quitting.
import { batch, createSignal } from 'solid-js';
import type { SavedWorkspace, WorkspaceRecoveryOffer } from '@digi/workbench-core/host/workspace.ts';
import type { NoticeAction, Notices } from '../notices/notices';
import type { WorkspaceFailure } from '../workspace/workspace-failure';

const CHECKPOINT_DROPPED = 'Checkpoint not found. The next start is a cold boot.';

/** The keys of the session's notices: each is one at a time. */
export const NOTICE = {
  failure: 'workspace.failure',
  recovery: 'workspace.recovery',
  warning: 'workspace.warning',
  cold: 'workspace.cold',
} as const;

export function createSessionView(options: {
  notices: Notices;
  /** What a failure the user can act on offers (the session's commands). */
  failureActions(action: WorkspaceFailure['action']): NoticeAction[];
  recoveryActions(): NoticeAction[];
}) {
  const { notices } = options;
  const [dspWorkspace, setDspWorkspace] = createSignal<SavedWorkspace>();
  /** What the open said about a checkpoint it dropped: it stays the note until a start gives a reason of its own. */
  let droppedNote: string | undefined;
  const say = (key: string, text: string | undefined) =>
    text ? notices.post({ key, tone: 'info', text }) : notices.clear(key);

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
    coldNotice: (text: string | undefined) => say(NOTICE.cold, text ?? droppedNote),
    /** A workspace is the open one: the notices of the one before it go. */
    opened(workspace: SavedWorkspace) {
      batch(() => {
        setDspWorkspace(workspace);
        notices.clear(NOTICE.recovery);
        notices.clear(NOTICE.warning);
        droppedNote = workspace.checkpointDropped ? CHECKPOINT_DROPPED : undefined;
        say(NOTICE.cold, droppedNote);
      });
    },
  };
}

export type SessionView = ReturnType<typeof createSessionView>;
