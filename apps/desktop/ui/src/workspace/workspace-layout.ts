// The layout of the open workspace (what the dock and the inspector hold, not the sidebar): page storage per workspace id, `digikit.layout.<id>`, through the
// injected KeyValue. It is not part of the document and never marks the workspace changed; the saved folder is not touched by it. When a
// workspace opens its layout is applied, else the app default (layout.ts); every change of the dock is stored under the open workspace's id.
// A Save As gives the copy a new id: `adopt` hands the layout over. Host tests: tests/workspace/workspace-layout.test.ts.
import { createEffect, createMemo, on, type Accessor } from 'solid-js';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import type { LayoutOwner } from '../layout/layout';

/** The storage key of the layout of workspace `id`. */
export const layoutKey = (id: string) => `digikit.layout.${id}`;

/** What the layout owner offers the rest of the shell. */
export interface WorkspaceLayout {
  /** The workspace `to` starts with the layout of workspace `from` (none stored for `from`: nothing to copy). Safe to repeat. */
  adopt(from: string, to: string): void;
}

export function bindWorkspaceLayout(options: {
  storage: KeyValue;
  layout: LayoutOwner;
  /** The id of the open workspace (the unsaved slot has its own); none while no workspace is open. */
  id: Accessor<string | undefined>;
}): WorkspaceLayout {
  const { storage, layout } = options;
  // a memo: the workspace changes with every edit of its document, and only a new id is a new workspace
  const id = createMemo(options.id);
  /** The workspace the dock is showing, and the layout text that storage holds or the default gave (a default is stored only once changed). */
  let shown: { id: string; text: string } | undefined;

  const stored = (of: string): unknown => {
    const text = storage.get(layoutKey(of));
    if (text === null) return null;
    try {
      return JSON.parse(text);
    } catch {
      return null;
    }
  };

  createEffect(
    on(id, (next) => {
      shown = undefined;
      if (next === undefined) return;
      if (!layout.apply(stored(next))) layout.reset();
      shown = { id: next, text: JSON.stringify(layout.layout()) };
    }),
  );
  createEffect(
    on(
      () => JSON.stringify(layout.layout()),
      (text) => {
        if (!shown || text === shown.text) return;
        storage.set(layoutKey(shown.id), text);
        shown = { ...shown, text };
      },
      { defer: true },
    ),
  );
  return {
    adopt(from, to) {
      const text = storage.get(layoutKey(from));
      if (text !== null) storage.set(layoutKey(to), text);
    },
  };
}
