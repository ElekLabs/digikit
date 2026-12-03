// Settings › Keyboard Shortcuts: the shortcut table as a read-only list, for every platform.
import { For } from 'solid-js';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { shortcutGroups } from './shortcut-list';

export default function KeyboardShortcuts(props: { platform: Platform }) {
  return (
    <section id="settings-shortcuts" aria-label="Keyboard Shortcuts">
      <h3>Keyboard Shortcuts</h3>
      <For each={shortcutGroups(props.platform)}>
        {(group) => (
          <dl class="shortcut-list" aria-label={group.title}>
            <h4>{group.title}</h4>
            <For each={group.rows}>
              {(row) => (
                <div>
                  <dt>{row.label}</dt>
                  <dd>
                    <kbd>{row.keys}</kbd>
                  </dd>
                </div>
              )}
            </For>
          </dl>
        )}
      </For>
    </section>
  );
}
