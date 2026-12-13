// The native menu (macOS) as data: the items of `menuLayout` with the state the router says of each, and the Open Recent submenu from the
// recent list. The host draws it and knows no command (src-tauri/src/native_menu.rs); a click comes back as the command id and argument.
import type { NativeMenuEntry, NativeMenuSpec, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { createEffect, createMemo, onCleanup, onMount, type Accessor } from 'solid-js';
import type { CommandRouter } from './command-router';
import { isCommandId, labelOf, menuLayout, specOf, type CommandId } from './command-table';

export interface RecentWorkspace {
  name: string;
  root: string;
}

export function nativeMenuSpec(
  router: Pick<CommandRouter, 'state'>,
  recent: readonly RecentWorkspace[],
): NativeMenuSpec {
  const item = (id: CommandId, arg?: string, label: string = labelOf(id)): NativeMenuEntry => {
    const { enabled, checked } = router.state(id, arg);
    return {
      kind: 'item',
      id,
      ...(arg !== undefined && { arg }),
      label,
      ...(specOf(id).accelerator && { accelerator: specOf(id).accelerator }),
      enabled,
      ...(checked !== undefined && { checked }),
    };
  };
  const recents = (): NativeMenuEntry =>
    ({
      kind: 'submenu',
      label: 'Open Recent',
      enabled: true,
      items: recent.length
        ? recent.map((entry) => item('open', entry.root, entry.name))
        : [{ kind: 'item', id: '', label: 'No recent workspaces', enabled: false }],
    }) satisfies NativeMenuEntry;
  const entry = (slot: CommandId | 'recent' | '-'): NativeMenuEntry =>
    slot === '-' ? { kind: 'separator' } : slot === 'recent' ? recents() : item(slot);
  return { menus: Object.entries(menuLayout).map(([title, slots]) => ({ title, items: slots.map(entry) })) };
}

/**
 * Send the native menu to the host, now and whenever a state, a check or the recent list changes, and run the commands it sends back. A
 * click goes through the router like every other surface. Call it in a reactive owner: the listener ends with it.
 */
export function bindNativeMenu(options: {
  host: Pick<WorkspaceHost, 'onMenuCommand' | 'setMenu'>;
  router: CommandRouter;
  recent: Accessor<readonly RecentWorkspace[]>;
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
