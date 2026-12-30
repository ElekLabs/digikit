// The app's target and the workspace: the device event. A device that connects is an event the session plans (`deviceConnected`); only Select
// Target writes the document's target. A device that leaves changes the facts, which read the connection, and no command. This turns what the
// app reports into the command, and shows the Target menu's warning. It holds no rule: the planner decides whether an event records anything.
import { createEffect, createMemo, on } from 'solid-js';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { Command } from '../session/command';
import { modelWarning } from './workspace-decisions';

export function createWorkspaceTarget(options: {
  target: { current(): Target; device(): string | undefined };
  document: { root(): string | undefined; current(): WorkspaceDocument | undefined };
  /** The time of an event (ISO text goes into the command). */
  now(): Date;
  submit(command: Command): Promise<unknown>;
}) {
  // the event: a device answers on the selected port, with a workspace open or opened (the root is read so that a workspace opened while a
  // device is connected is told too)
  createEffect(
    on(
      () => [options.target.current(), options.target.device(), options.document.root()] as const,
      ([target, device]) => {
        if (target.kind === 'midi' && device) {
          void options.submit({ kind: 'deviceConnected', device, at: options.now().toISOString() });
        }
      },
      { defer: true },
    ),
  );
  return {
    /** The Target menu's warning: the connected device is another model than the workspace's. */
    warning: createMemo(() =>
      options.target.current().kind === 'midi'
        ? modelWarning(options.document.current(), options.target.device())
        : undefined,
    ),
  };
}
