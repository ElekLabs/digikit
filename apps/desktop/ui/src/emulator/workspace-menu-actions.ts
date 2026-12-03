import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { createEffect, onCleanup, onMount, type Accessor } from 'solid-js';
import type { createWorkspace } from '../workspace';
import type { WorkspaceCommandId } from '../workspace-commands';

/**
 * Bind the workspace actions to the visible Emulator pane, not the lifetime of its saved workspace. The native File menu (macOS) sends them as
 * events; `run` is the same route for the in-app shortcuts elsewhere. Both stop while the actions are disabled.
 */
export function bindWorkspaceMenu(options: {
  host: Pick<WorkspaceHost, 'onAction' | 'setActionsEnabled'>;
  actions: Pick<ReturnType<typeof createWorkspace>, 'newWorkspace' | 'open' | 'save' | 'saveAs' | 'close' | 'attach'>;
  enabled: Accessor<boolean>;
  /** Rename opens the menu's own popover, so it is the shell's to run. */
  rename(): void;
  report(message: string): void;
}) {
  const { host, actions, enabled, rename, report } = options;
  // the ids are the workspace commands' (workspace-commands.ts): the native File menu's items carry the same
  const routes = new Map<WorkspaceCommandId, () => void>([
    ['new', actions.newWorkspace],
    ['open', () => actions.open()],
    ['save', actions.save],
    ['save-as', actions.saveAs],
    ['rename', rename],
    ['close', actions.close],
    ['attach', actions.attach],
  ]);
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
    if (!active || !enabled() || !route) return;
    route();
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
    void host.setActionsEnabled?.(enabled()).catch(reportIfActive);
  });
  return { run };
}
