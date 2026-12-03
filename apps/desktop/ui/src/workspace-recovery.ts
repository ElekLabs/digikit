// The recovery copy of a saved workspace. A saved workspace's folder changes only at Save, so the edits not saved yet are written to a copy
// in the app's own folder, keyed by the workspace id: the document a few seconds after the last edit, and the card's overlay with it at the
// autosave cadence when the card changed. Save and a Close that discards delete the copy. The unsaved slot has no copy (it is its own
// recovery). On open, `recoveryOffer` (workspace-decisions.ts) decides what the copy is worth.
import { createEffect, getOwner, onCleanup, untrack } from 'solid-js';
import type { WorkspaceDocument, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { WorkspaceDocumentOwner } from './workspace-document';
import { withSavedCard } from './workspace-edits';

/** How long after the last edit the document is written to the copy. */
export const RECOVERY_DELAY_MS = 4000;

export function createWorkspaceRecovery(options: {
  host: Pick<WorkspaceHost, 'saveRecovery' | 'discardRecovery'>;
  document: WorkspaceDocumentOwner;
  /** Whether the open workspace keeps a copy: a saved one does, the unsaved slot does not. */
  active(): boolean;
  /** The mounted card, if any. */
  card(): string | undefined;
  /** The digest of the live card when it differs from its checkpoint (or from the card as it started), else nothing. */
  cardChange(): Promise<string | undefined>;
  onError(error: unknown): void;
}) {
  const { host, document } = options;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The workspace the state below belongs to. */
  let id: string | undefined;
  /** What the host wrote for the last card write: its checkpoint and pin go into the later writes of the document alone. */
  let withCard: WorkspaceDocument | undefined;
  let cardDigest: string | undefined;
  let written = false;
  /** The saved copy last seen: a new one means a save happened. */
  let lastSaved: WorkspaceDocument | undefined;

  function forget() {
    withCard = undefined;
    cardDigest = undefined;
    written = false;
  }

  async function write(card?: string) {
    const doc = document.current();
    const root = document.root();
    if (!doc || !root) return;
    const sent = !card && withCard ? withSavedCard(doc, withCard) : doc;
    const result = await host.saveRecovery(root, card, sent);
    if (card) withCard = result;
    written = true;
  }

  async function discard() {
    clearTimeout(timer);
    const current = document.current()?.id ?? id;
    forget();
    if (current) await host.discardRecovery(current).catch(options.onError);
  }

  /** The document changed (an edit, a save, another workspace): write it soon when it has unsaved changes; a save deletes the copy. */
  function follow() {
    clearTimeout(timer);
    const doc = document.current();
    if (doc?.id !== id) {
      id = doc?.id;
      forget();
    }
    const saved = document.saved();
    const savedNow = saved !== lastSaved;
    lastSaved = saved;
    if (!doc || !options.active()) return;
    if (document.changed()) timer = setTimeout(() => void write().catch(options.onError), RECOVERY_DELAY_MS);
    else if (written && savedNow) void discard();
  }

  createEffect(() => {
    document.current();
    document.saved();
    untrack(follow);
  });
  if (getOwner()) onCleanup(() => clearTimeout(timer));

  return {
    /** The autosave tick: when the card changed since the last copy, write the document with the card's overlay. */
    async tick() {
      const mount = options.card();
      if (!options.active() || !mount) return;
      const digest = await options.cardChange();
      if (!digest || digest === cardDigest) return;
      clearTimeout(timer);
      await write(mount);
      cardDigest = digest;
    },
    /** Delete the copy (Save, a Close that discards, Discard of the offer). */
    discard,
  };
}
