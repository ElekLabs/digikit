// The one owner of the open workspace's document. It holds the document as the user has it (a Solid signal, read-only for everyone else)
// and the copy last saved to the folder. Every edit is a pure function (`workspace-edits.ts`) applied with `edit`; nothing here touches
// the disk. `changed()` compares the two (`workspace-machine.ts` owns what counts), so the header's marker and the Close, quit and switch
// questions follow the document.
import { createSignal } from 'solid-js';
import type { SavedWorkspace, WorkspaceDocument, WorkspaceWritten } from '@digi/workbench-core/host/workspace.ts';
import { newerCopy, userEdited, withMachineFields } from './workspace-machine';

interface Open {
  root: string;
  /** The open workspace as the app reads it: the root with the current document. The same object until the document changes. */
  view: SavedWorkspace;
  /** The document as the folder has it (what the last save, open or create gave). */
  saved: WorkspaceDocument;
  /** The document as it was when this workspace was opened or created: the unsaved slot's writes move `saved`, never this. */
  opened: WorkspaceDocument;
  /** The document as the user has it. */
  current: WorkspaceDocument;
}

export function createWorkspaceDocument() {
  const [state, setState] = createSignal<Open>();

  return {
    /** The open workspace with its document as the user has it, or none. */
    workspace(): SavedWorkspace | undefined {
      return state()?.view;
    },
    root: () => state()?.root,
    current: () => state()?.current,
    /** The document as the folder has it. */
    saved: () => state()?.saved,
    /** "User edited": the user's fields differ from the saved copy. It drives the Edited marker and the Close and quit questions. */
    changed(): boolean {
      const open = state();
      return !!open && userEdited(open.current, open.saved);
    },
    /** The user's fields differ from what the workspace had when it was opened (an edit the slot's own writes did not make go away). */
    openedEdited(): boolean {
      const open = state();
      return !!open && userEdited(open.current, open.opened);
    },
    /** "Newer copy": the user's fields or the card's checkpoint differ from the saved copy: work the folder lacks. */
    newer(): boolean {
      const open = state();
      return !!open && newerCopy(open.current, open.saved);
    },
    /** A workspace is opened or created: its document is both the saved copy and the current one. */
    open(workspace: SavedWorkspace) {
      setState({
        root: workspace.root,
        view: workspace,
        saved: workspace.document,
        opened: workspace.document,
        current: workspace.document,
      });
    },
    close() {
      setState(undefined);
    },
    /** Apply an edit. An edit that returns the document it was given changes nothing. */
    edit(change: (doc: WorkspaceDocument) => WorkspaceDocument) {
      const open = state();
      if (!open) return;
      const next = change(open.current);
      if (next !== open.current) setState({ ...open, view: { root: open.root, document: next }, current: next });
    },
    /**
     * A persist to the folder wrote `written` for the document `sent`. The saved copy is `sent` with the machine fields as written. The
     * current document takes the same fields, except those the page changed after `sent` (an image pin dropped, a running state
     * dropped): they keep the page's value, as do all the user's edits and the changed state. Answers the current document.
     */
    markSaved(written: WorkspaceWritten, sent: WorkspaceDocument): WorkspaceDocument | undefined {
      const open = state();
      if (!open || open.root !== written.root) return undefined;
      const current = withMachineFields(open.current, written.machine, sent);
      setState({
        root: open.root,
        opened: open.opened,
        view: { root: open.root, document: current },
        saved: withMachineFields(sent, written.machine),
        current,
      });
      return current;
    },
  };
}

export type WorkspaceDocumentOwner = ReturnType<typeof createWorkspaceDocument>;
