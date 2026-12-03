// The one saver of the open workspace. `save` is single-flight: one write runs at a time, and requests made while it runs collapse into ONE
// follow-up write of the latest document (the flags of the requests are merged). A failed write marks nothing saved, so the document stays
// changed. Save As runs after a running save and takes the latest document.
import type { SavedWorkspace, WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { WorkspaceDocumentOwner } from './workspace-document';

/** What a write includes besides the document: the mounted card's checkpoint, and with it the running state (a pause of 1 to 3 s). */
export interface SaveRequest {
  card: boolean;
  resume: boolean;
}

const merged = (a: SaveRequest | undefined, b: SaveRequest): SaveRequest =>
  a ? { card: a.card || b.card, resume: a.resume || b.resume } : b;

export function createWorkspaceSaver(options: {
  document: WorkspaceDocumentOwner;
  /** Write `document` into `root`; answers what the host wrote. */
  write(root: string, document: WorkspaceDocument, request: SaveRequest): Promise<SavedWorkspace>;
}) {
  const { document } = options;
  let running: Promise<void> | undefined;
  let waiting: SaveRequest | undefined;

  async function once(request: SaveRequest) {
    const root = document.root();
    const sent = document.current();
    if (!root || !sent) return;
    document.markSaved(await options.write(root, sent, request), sent);
  }

  async function drain(first: SaveRequest) {
    let next: SaveRequest | undefined = first;
    try {
      while (next) {
        waiting = undefined;
        await once(next);
        next = waiting;
      }
    } finally {
      // set before the answer settles, so a request made at that moment starts a save of its own; a failure leaves no hidden request behind
      running = undefined;
      waiting = undefined;
    }
  }

  return {
    /** Save the latest document. A save that runs already takes this request as its one follow-up; the answer settles when that is done. */
    save(request: SaveRequest): Promise<void> {
      if (running) {
        waiting = merged(waiting, request);
        return running;
      }
      // `drain` first yields at its first `await`, after `running` is set
      const started = drain(request);
      running = started;
      return started;
    },
    /**
     * Save As: after the save that runs, `create` makes the copy from the latest document (and its folder, `undefined` when no workspace is
     * open); the copy is the open workspace then, and later saves go to it. A `create` that answers nothing (cancelled) changes nothing.
     */
    async saveAs(
      create: (
        document: WorkspaceDocument | undefined,
        root: string | undefined,
      ) => Promise<SavedWorkspace | undefined>,
    ): Promise<SavedWorkspace | undefined> {
      await running?.catch(() => {});
      const created = await create(document.current(), document.root());
      if (created) document.open(created);
      return created;
    },
  };
}

export type WorkspaceSaver = ReturnType<typeof createWorkspaceSaver>;
