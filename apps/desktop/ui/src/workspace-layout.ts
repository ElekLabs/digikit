// The layout of the open workspace: it is kept in the workspace's own `layout.json` (its saved folder, or the unsaved slot), outside the
// document. It never marks the workspace changed and no save is needed: a change of the layout is written by itself, quietly, a second after the
// last change. When a workspace opens, its layout is applied, else the app default (dock.ts). Host tests: tests/workspace-layout.test.ts.
import { createEffect, createMemo, on, onCleanup, untrack, type Accessor } from 'solid-js';
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { Dock } from './dock';

/** How long after the last change the layout is written. */
export const LAYOUT_WRITE_MS = 1000;
/** The host's refusal of a folder that holds no workspace (Rust `layout::write`). */
const NOT_A_WORKSPACE = /not a workspace folder/i;

/** What the layout owner offers the rest of the shell. */
export interface WorkspaceLayout {
  /** Write what waits now, to the workspace it was made in; resolves when the write is done (it never rejects: a failure goes to `report`). */
  flush(): Promise<void>;
  /**
   * Run a Save As: what waits is written to the old workspace first, and the new root that follows keeps the layout in memory (it is the truth;
   * the new folder got a copy that this writes again, so a failed copy loses nothing) instead of reading the folder.
   */
  duringSaveAs<T>(save: () => Promise<T>): Promise<T>;
}

export function bindWorkspaceLayout(options: {
  host: Pick<WorkspaceHost, 'readLayout' | 'writeLayout'>;
  dock: Dock;
  /** The location of the open workspace (its folder or the slot); none while no workspace is open. */
  root: Accessor<string | undefined>;
  /** A write or read that failed: for the Log. Nothing else shows it. */
  report(message: string): void;
  /** A write that does not matter (default: dropped). */
  debug?(message: string): void;
  delayMs?: number;
}): WorkspaceLayout {
  const { host, dock, report } = options;
  const debug = options.debug ?? (() => {});
  // a memo: the workspace changes with every edit of its document, and only a new location is a new workspace
  const root = createMemo(options.root);
  const delay = options.delayMs ?? LAYOUT_WRITE_MS;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Where the layout is written, and what is already there (so a layout just read is not written back). */
  let place: { root: string; written: string } | undefined;
  let pending: { root: string; text: string } | undefined;
  let opening = 0;

  /** The writes that run: `flush` waits for them. */
  const running = new Set<Promise<void>>();
  const send = (target: { root: string; text: string }) => {
    if (!host.writeLayout) return;
    const write: Promise<void> = host
      .writeLayout(target.root, JSON.parse(target.text))
      .catch((error: unknown) => {
        const text = error instanceof Error ? error.message : String(error);
        // a folder that is gone (the workspace closed or removed while a write waited) is nothing to tell the user
        if (NOT_A_WORKSPACE.test(text)) debug(`The layout was not saved: ${text}`);
        else report(`The layout could not be saved: ${text}`);
      })
      .finally(() => running.delete(write));
    running.add(write);
  };
  /** Write what waits now (before the workspace changes: the layout belongs to the one it was made in). */
  const flushNow = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
    const waiting = pending;
    pending = undefined;
    if (waiting) send(waiting);
  };
  const flush = async () => {
    flushNow();
    await Promise.all(running);
  };
  /** Set while a Save As runs: the root that changes is the same workspace, in a new folder. */
  let savingAs = false;

  // a workspace opens: its layout, else the app default
  createEffect(
    on(root, (next) => {
      flushNow();
      place = undefined;
      const mine = ++opening;
      if (next !== undefined && savingAs) {
        // Save As: what the dock shows is the layout; the folder only gets it again
        const text = JSON.stringify(dock.layout());
        place = { root: next, written: text };
        send({ root: next, text });
        return;
      }
      if (next === undefined || !host.readLayout) return;
      void host
        .readLayout(next)
        .catch((error: unknown) => {
          report(`The layout could not be read: ${error instanceof Error ? error.message : String(error)}`);
          return null;
        })
        .then((saved) => {
          if (mine !== opening) return;
          if (saved === null || !dock.apply(saved)) dock.reset();
          // what the file holds now is what the dock shows now (a default is not written until the user changes something)
          place = { root: next, written: JSON.stringify(dock.layout()) };
        });
    }),
  );

  // a change of the layout: written after a pause
  createEffect(
    on(
      () => JSON.stringify(dock.layout()),
      (text) => {
        if (!place || text === place.written) return;
        const target = { root: place.root, text };
        place = { ...place, written: text };
        pending = target;
        if (timer !== undefined) clearTimeout(timer);
        timer = setTimeout(flush, delay);
      },
      { defer: true },
    ),
  );
  onCleanup(() => {
    untrack(flushNow);
    opening++;
  });
  return {
    flush,
    async duringSaveAs(save) {
      await flush();
      savingAs = true;
      try {
        return await save();
      } finally {
        savingAs = false;
      }
    },
  };
}
