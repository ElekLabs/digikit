// The one owner of the open workspace's document. It holds the document as the user has it (a Solid signal, read-only for everyone else)
// and the copy last saved to the folder. Every edit is a pure function (`workspace-edits.ts`) applied with `edit`; nothing here touches
// the disk. `changed()` compares the two, so the header's marker and the Close, quit and switch questions follow the document.
import { createSignal } from 'solid-js';
import type { SavedWorkspace, WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { withSavedCard } from './workspace-edits';

interface Open {
  root: string;
  /** The open workspace as the app reads it: the root with the current document. The same object until the document changes. */
  view: SavedWorkspace;
  /** The document as the folder has it (what the last save, open or create gave). */
  saved: WorkspaceDocument;
  /** The document as the user has it. */
  current: WorkspaceDocument;
}

/** Keys sorted at every depth, so two documents with the same content give the same text whatever order their fields were made in. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>)
      .filter(([, v]) => v !== undefined)
      .sort(([a], [b]) => (a < b ? -1 : 1));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`).join(',')}}`;
  }
  return JSON.stringify(value) ?? 'null';
}

/**
 * The content of a document for the changed state. What a device shows (`hardware.lastSeen`) is a fact the app saw, not an edit: it is
 * left out, so it never marks the workspace changed, and it is written with the next save.
 */
function content(doc: WorkspaceDocument): string {
  const hardware = doc.hardware && { ...doc.hardware, lastSeen: undefined };
  const emulator = doc.emulator && { ...doc.emulator, resume: undefined };
  return canonical({ ...doc, hardware, emulator });
}

/** Whether two documents have the same content as far as the changed state counts it. */
export function sameContent(a: WorkspaceDocument, b: WorkspaceDocument): boolean {
  return content(a) === content(b);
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
    /** Whether the content differs from the saved copy (not counting what a device showed). */
    changed(): boolean {
      const open = state();
      return !!open && !sameContent(open.current, open.saved);
    },
    /** A workspace is opened or created: its document is both the saved copy and the current one. */
    open(workspace: SavedWorkspace) {
      setState({ root: workspace.root, view: workspace, saved: workspace.document, current: workspace.document });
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
     * A save wrote `written` for the document `sent`. The saved copy is what was written. The current document is that too, unless it was
     * edited while the save ran: then it keeps its edits and takes the card's state from the save, and stays changed.
     */
    markSaved(written: SavedWorkspace, sent: WorkspaceDocument) {
      const open = state();
      if (!open || open.root !== written.root) return;
      const current = open.current === sent ? written.document : withSavedCard(open.current, written.document);
      setState({
        root: open.root,
        view: open.current === sent ? written : { root: open.root, document: current },
        saved: written.document,
        current,
      });
    },
  };
}

export type WorkspaceDocumentOwner = ReturnType<typeof createWorkspaceDocument>;
