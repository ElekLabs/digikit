// The document facts of the session from the documents the owner holds: the one place the pure rules of workspace-machine.ts and
// `isEmpty` meet the facts, so the planner reads booleans.
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { newerCopy, userEdited } from '../workspace/workspace-machine';
import type { DocumentFacts } from './session-state';

export function documentFacts(input: {
  current: WorkspaceDocument;
  /** The document as the folder has it. */
  saved: WorkspaceDocument;
  /** The document as it was when the workspace was opened. */
  opened: WorkspaceDocument;
  slot: boolean;
  recoveryOffered?: boolean;
  copied?: DocumentFacts['copied'];
}): DocumentFacts {
  return {
    doc: input.current,
    slot: input.slot,
    edited: userEdited(input.current, input.saved),
    newer: newerCopy(input.current, input.saved),
    openedEdited: userEdited(input.current, input.opened),
    recoveryOffered: input.recoveryOffered ?? false,
    ...(input.copied && { copied: input.copied }),
  };
}
