// Settings › Layout: the pane toggles and the two View commands (view-commands.ts), for every platform (macOS has them in the View menu as well).
import { For } from 'solid-js';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { paneCommands, viewCommands, type PaneCommandId } from './view-commands';

export default function LayoutSettings(props: {
  platform: Platform;
  /** Whether each pane is shown. */
  panes: Record<PaneCommandId, boolean>;
  toggle(id: PaneCommandId): void;
  use(): void;
  reset(): void;
}) {
  return (
    <section id="settings-layout" aria-label="Layout">
      <h3>Layout</h3>
      <p class="note">Each workspace saves its dock and inspector. New workspaces start with the default layout.</p>
      <For each={Object.entries(paneCommands) as [PaneCommandId, (typeof paneCommands)[PaneCommandId]][]}>
        {([id, spec]) => (
          <label>
            <span>
              {spec.label} <kbd>{formatShortcut(spec.accelerator, props.platform)}</kbd>
            </span>
            <input type="checkbox" checked={props.panes[id]} onChange={() => props.toggle(id)} />
          </label>
        )}
      </For>
      <div class="acts">
        <button type="button" class="tb" onClick={props.use}>
          {viewCommands['use-layout-default'].label}
        </button>
        <button type="button" class="tb" onClick={props.reset}>
          {viewCommands['reset-layout'].label}
        </button>
      </div>
    </section>
  );
}
