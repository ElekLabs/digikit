// The app's quit goes through the page: the host holds a close or quit request back and asks `decide`, which asks the user when the open
// workspace has changes (Save, Don't Save, Cancel) and answers whether the app may quit now. The host's own fallback covers a page that
// does not answer. Bound for the life of the shell, not of a pane.
import type { WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { onCleanup, onMount } from 'solid-js';

export function bindQuit(options: {
  host: Pick<WorkspaceHost, 'onQuitRequested'>;
  /** Whether the app may quit now (`workspace.quit`). */
  decide(): Promise<boolean>;
  report(message: string): void;
}) {
  let active = true;
  let unlisten: (() => void) | undefined;
  onCleanup(() => {
    active = false;
    unlisten?.();
  });
  onMount(() => {
    void options.host
      .onQuitRequested?.(options.decide)
      .then((unsubscribe) => {
        if (active) unlisten = unsubscribe;
        else unsubscribe();
      })
      .catch((error) => {
        if (active) options.report(String(error));
      });
  });
}
