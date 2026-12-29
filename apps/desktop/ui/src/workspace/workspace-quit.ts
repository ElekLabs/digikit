// The app's quit goes through the page: the host holds a close or quit request back and asks `decide`, which asks the user when the open
// workspace has changes (Save, Don't Save, Cancel) and answers whether the app may quit now, and whether the host is to keep the
// workspace as it goes (`QuitDecision`). The host's own fallback covers a page that does not answer. Bound for the life of the shell, not of a pane.
import type { QuitDecision, WorkspaceHost } from '@digi/workbench-core/host/workspace.ts';
import { onCleanup, onMount } from 'solid-js';

export function bindQuit(options: {
  host: Pick<WorkspaceHost, 'onQuitRequested'>;
  /** Whether the app may quit now (`workspace.quit`). */
  decide(): Promise<QuitDecision>;
  /** Ends what would go on without the app (notes that sound), before it goes; bounded by its owner. */
  leaving(): Promise<void>;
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
      .onQuitRequested?.(async () => {
        const decision = await options.decide();
        if (decision !== 'stay') await options.leaving().catch(() => {});
        return decision;
      })
      .then((unsubscribe) => {
        if (active) unlisten = unsubscribe;
        else unsubscribe();
      })
      .catch((error) => {
        if (active) options.report(String(error));
      });
  });
}
