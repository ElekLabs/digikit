// The workspace and the app's target: the target the user selects while a workspace is open is the workspace's, and a device that connects
// shows what it is. The decisions are pure (`targetWrite`, `lastSeenWrite`, `modelWarning`); this runs them on the document.
import { createEffect, createMemo, on, untrack } from 'solid-js';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { lastSeenWrite, modelWarning, targetWrite, type HardwareFacts } from './workspace-decisions';
import { withLastSeen, withTarget } from './workspace-edits';

export function createWorkspaceTarget(options: {
  target: { current(): Target; device(): string | undefined };
  document: {
    root(): string | undefined;
    current(): WorkspaceDocument | undefined;
    edit(change: (doc: WorkspaceDocument) => WorkspaceDocument): void;
  };
  hardware: { read(port?: string): Promise<HardwareFacts> };
}) {
  const { document } = options;
  // The target the user selects while a workspace is open is the workspace's. A change the workspace makes itself (starting the emulator,
  // opening a device workspace) is the document's already.
  let moving = 0;
  async function moveTarget(change: () => Promise<void>) {
    moving++;
    try {
      await change();
    } finally {
      moving--;
    }
  }
  createEffect(
    on(
      () => [options.target.current(), options.target.device()] as const,
      ([target, deviceId]) => {
        const doc = untrack(document.current);
        if (!doc || moving > 0) return;
        const write = targetWrite(doc, target, deviceId);
        if (write) document.edit((current) => withTarget(current, write.kind, write.port));
      },
      { defer: true },
    ),
  );
  // A device connects while a workspace of its model is open: the document keeps what it shows (OS, runtime, image id). It is a fact, not an
  // edit: it does not mark the workspace changed and is written with the next save. Another model writes nothing; the Target menu says so
  // (`warning`).
  let reading = 0;
  const root = createMemo(() => document.root());
  createEffect(
    on(
      () => [options.target.current(), options.target.device(), root()] as const,
      async ([target, deviceId, root]) => {
        const attempt = ++reading;
        if (!root || target.kind !== 'midi' || !deviceId) return;
        if (modelWarning(untrack(document.current), deviceId)) return;
        const facts = await options.hardware.read().catch(() => undefined);
        const doc = untrack(document.current);
        if (!facts || attempt !== reading || untrack(document.root) !== root || !doc) return;
        const seen = lastSeenWrite(doc, facts, new Date());
        if (seen) document.edit((current) => withLastSeen(current, seen));
      },
      { defer: true },
    ),
  );
  return {
    moveTarget,
    /** The Target menu's warning: the connected device is another model than the workspace's. */
    warning: createMemo(() =>
      options.target.current().kind === 'midi' ? modelWarning(document.current(), options.target.device()) : undefined,
    ),
  };
}
