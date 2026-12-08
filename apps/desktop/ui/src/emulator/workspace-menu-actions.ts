import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { createEffect, onCleanup, onMount } from 'solid-js';
import type { Command } from '../session/command';
import type { Explained } from '../session/planner';
import { commandOf, nativeStates, workspaceCommands, type WorkspaceCommandId } from '../workspace-commands';

/**
 * Bind the workspace actions to the visible Emulator pane, not the lifetime of its saved workspace. The native File menu (macOS) sends them as
 * events; `run` is the same route for the in-app shortcuts elsewhere. Each native item is enabled where the planner enables its command; one that is refused anyway (a late event) says why in the status bar.
 */
export function bindWorkspaceMenu(options: {
  host: Pick<WorkspaceHost, 'onAction' | 'setActionStates'>;
  session: { submit(command: Command): Promise<unknown> };
  /** What the planner says of a command now: the native items follow it, one by one. */
  explain(command: Command): Explained;
  /** The status bar's line: why a refused command did nothing. */
  announce(text: string): void;
  /** Rename opens the menu's own popover, so it is the shell's to run (where the planner enables it). */
  rename(): void;
  report(message: string): void;
}) {
  const { host, session, explain, announce, rename, report } = options;
  // the ids are the workspace commands' (workspace-commands.ts): the native File menu's items carry the same
  const ids = Object.keys(workspaceCommands) as WorkspaceCommandId[];
  const routes = new Map<WorkspaceCommandId, () => void>(
    ids.map((id) => [id, id === 'rename' ? rename : () => void session.submit(commandOf(id))]),
  );
  let active = true;
  let unlisten: (() => void) | undefined;
  const reportIfActive = (error: unknown) => {
    if (active) report(String(error));
  };
  onCleanup(() => {
    active = false;
    unlisten?.();
  });
  const run = (action: string) => {
    const route = routes.get(action as WorkspaceCommandId);
    // The native menu update may still be in flight after a target switch.
    if (!active || !route) return;
    const explained = explain(commandOf(action as WorkspaceCommandId));
    // the native item was grey, so only a late event is refused here
    if (explained.enabled) route();
    else if (explained.reason) announce(explained.reason);
  };
  onMount(() => {
    void host
      .onAction?.(run)
      .then((unsubscribe) => {
        if (active) unlisten = unsubscribe;
        else unsubscribe();
      })
      .catch(reportIfActive);
  });
  createEffect(() => {
    void host.setActionStates?.(nativeStates(explain)).catch(reportIfActive);
  });
  return { run };
}
