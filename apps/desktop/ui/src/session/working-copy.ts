// The recovery copy of the open workspace (its working folder): what the autosave last wrote to it, and its deletion. The autosave rule asks
// `copied()` whether the copy has the document and the card already; a write to the saved folder makes it stale.
import type { WorkspaceDocument, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { DocumentFacts } from './session-state';

export function createWorkingCopy(options: {
  host: Pick<WorkspaceHost, 'discardRecovery'>;
  document: { current(): WorkspaceDocument | undefined; newer(): boolean };
}) {
  /** What the last working-folder write had: the same document and card need no second one. */
  let copied: { doc: WorkspaceDocument | undefined; digest: string | undefined } | undefined;
  return {
    /** What the copy has of the current document, when it has it. */
    copied(): DocumentFacts['copied'] {
      const doc = options.document.current();
      return copied && copied.doc === doc ? { digest: copied.digest } : undefined;
    },
    /** The autosave wrote `doc` and the card with `digest` to the working folder. */
    made(doc: WorkspaceDocument | undefined, digest: string | undefined) {
      copied = { doc, digest };
    },
    /** The copy is not what it was (the saved folder was written, or a write failed). */
    stale() {
      copied = undefined;
    },
    /** Delete the working folder of `id`; `whenClean`: only when nothing newer than the saved folder is left (an edit made while saving is). */
    async discard(id: string, whenClean: boolean) {
      if (whenClean && options.document.newer()) return;
      await options.host.discardRecovery(id);
    },
  };
}

export type WorkingCopy = ReturnType<typeof createWorkingCopy>;
