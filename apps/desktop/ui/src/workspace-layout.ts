// The layout of the open workspace: it is kept in the workspace's own `layout.json` (its saved folder, or the unsaved slot), outside the
// document. It never marks the workspace changed and no save is needed: a change of the layout is written by itself, quietly, a second after the
// last change. When a workspace opens, its layout is applied, else the app default (dock.ts). Host tests: tests/workspace-layout.test.ts.
import { createEffect, createMemo, on, onCleanup, untrack, type Accessor } from 'solid-js';
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import type { Dock } from './dock';

/** How long after the last change the layout is written. */
export const LAYOUT_WRITE_MS = 1000;

export function bindWorkspaceLayout(options: {
  host: Pick<WorkspaceHost, 'readLayout' | 'writeLayout'>;
  dock: Dock;
  /** The location of the open workspace (its folder or the slot); none while no workspace is open. */
  root: Accessor<string | undefined>;
  /** A write or read that failed: for the Log. Nothing else shows it. */
  report(message: string): void;
  delayMs?: number;
}) {
  const { host, dock, report } = options;
  // a memo: the workspace changes with every edit of its document, and only a new location is a new workspace
  const root = createMemo(options.root);
  const delay = options.delayMs ?? LAYOUT_WRITE_MS;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Where the layout is written, and what is already there (so a layout just read is not written back). */
  let place: { root: string; written: string } | undefined;
  let pending: { root: string; text: string } | undefined;
  let opening = 0;

  const send = (target: { root: string; text: string }) => {
    if (!host.writeLayout) return;
    void host.writeLayout(target.root, JSON.parse(target.text)).catch((error: unknown) => {
      report(`The layout could not be saved: ${error instanceof Error ? error.message : String(error)}`);
    });
  };
  /** Write what waits now (before the workspace changes: the layout belongs to the one it was made in). */
  const flush = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
    const waiting = pending;
    pending = undefined;
    if (waiting) send(waiting);
  };

  // a workspace opens: its layout, else the app default
  createEffect(
    on(root, (next) => {
      flush();
      place = undefined;
      const mine = ++opening;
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
    untrack(flush);
    opening++;
  });
}
