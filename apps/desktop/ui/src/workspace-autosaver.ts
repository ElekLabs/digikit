// What the autosave writes and when that is not needed: the unsaved slot to its slot, a saved workspace to its working folder (its recovery
// copy; the saved folder changes only at Save). `createAutosave` (workspace-autosave.ts) owns the timers; this owns what one write does.
import { getOwner, onCleanup } from 'solid-js';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { createAutosave } from './workspace-autosave';
import type { Persister } from './workspace-persister';

export function createAutosaver(options: {
  /** Now is a good time: nothing holds the emulator, the workspace is open and not being left. */
  ready(): boolean;
  persister: Pick<Persister, 'persist'>;
  document: { current(): WorkspaceDocument | undefined; changed(): boolean };
  isSlot(): boolean;
  card(): string | undefined;
  /** The digest of the live card when it differs from the last checkpoint. */
  cardChange(): Promise<string | undefined>;
}) {
  /** The document a write to the folder last made current: not an edit. */
  let settled: WorkspaceDocument | undefined;
  /** What the last working-folder write had: the same document and card need no second one. */
  let copied: { doc: WorkspaceDocument | undefined; digest: string | undefined } | undefined;

  // A few seconds after an edit and on a slow tick, the workspace is written where a crash loses little. Not while a job holds the emulator.
  const stop = createAutosave({
    ready: options.ready,
    edited: options.document.current,
    save: async (why) => {
      // what a Save or a slot write just made the document is not an edit
      if (why === 'edit' && options.document.current() === settled) return;
      const slot = options.isSlot();
      const digest = await options.cardChange();
      if (!options.document.changed() && !digest) return;
      const doc = options.document.current();
      const last = copied;
      if (!slot && last !== undefined && last.doc === doc && last.digest === digest) return;
      const done = await options.persister.persist({
        target: slot ? 'folder' : 'working',
        capture: options.card() ? 'overlay' : 'none',
        quiet: true,
        background: true,
      });
      // `done` is true only when the write of this request was made
      copied = done && !slot ? { doc, digest } : undefined;
    },
  });
  if (getOwner()) onCleanup(stop);

  return {
    /** A write to the saved folder made `doc` current: it is not an edit, and the working folder's copy is not what it was. */
    saved(doc: WorkspaceDocument) {
      copied = undefined;
      settled = doc;
    },
  };
}
