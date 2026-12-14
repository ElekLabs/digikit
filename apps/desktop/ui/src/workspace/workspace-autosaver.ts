// When the open workspace is written without a Save: a few seconds after an edit, and on a slow tick (the card changes without edits). The
// timers (`createAutosave`) only ask: the planner decides whether anything is worth writing and whether now is a good time (`autosave`).
import { getOwner, onCleanup } from 'solid-js';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { createAutosave } from './workspace-autosave';
import type { Command } from '../session/command';

export function createAutosaver(options: {
  submit(command: Command): Promise<unknown>;
  document: { current(): WorkspaceDocument | undefined };
}) {
  const stop = createAutosave({
    edited: options.document.current,
    save: async (why) => void (await options.submit({ kind: 'autosave', why })),
  });
  if (getOwner()) onCleanup(stop);
}
