// Binds the native menu (macOS) to the page: the spec goes to the host whenever it changes, and a click runs its command.
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { createEffect, createMemo, onCleanup, onMount, type Accessor } from 'solid-js';
import type { RecentWorkspace } from '../workspace/workspaces';
import type { CommandRouter } from './command-router';
import { isCommandId } from './command-table';
import { nativeMenuSpec } from './native-menu-spec';

/**
 * Send the native menu to the host, now and whenever a state, a check or the recent list changes, and run the commands it sends back. A
 * click goes through the router like every other surface. Call it in a reactive owner: the listener ends with it.
 */
export function bindNativeMenu(options: {
  host: Pick<WorkspaceHost, 'onMenuCommand' | 'setMenu'>;
  router: CommandRouter;
  recent: Accessor<readonly Pick<RecentWorkspace, 'name' | 'root'>[]>;
  report(message: string): void;
}) {
  const { host, router, recent, report } = options;
  let active = true;
  let unlisten: (() => void) | undefined;
  const reportIfActive = (error: unknown) => {
    if (active) report(String(error));
  };
  onCleanup(() => {
    active = false;
    unlisten?.();
  });
  // a new object on every read of the router's signals: the host is sent only what changed
  const spec = createMemo(() => nativeMenuSpec(router, recent()), undefined, {
    equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
  });
  onMount(() => {
    void host
      .onMenuCommand?.(({ id, arg }) => {
        if (active && isCommandId(id)) router.run(id, arg);
      })
      .then((unsubscribe) => {
        if (active) unlisten = unsubscribe;
        else unsubscribe();
      })
      .catch(reportIfActive);
  });
  createEffect(() => {
    void host.setMenu?.(spec()).catch(reportIfActive);
  });
}
