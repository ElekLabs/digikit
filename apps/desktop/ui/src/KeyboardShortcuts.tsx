// Settings › Keyboard shortcuts: the shortcut table as a read-only list, for every platform. Label on the left, the key caps on the right.
import { For } from 'solid-js';
import type { Platform } from '@digi/workbench-core/platform.ts';
import KeyCap from '@digi/workbench-core/ui/settings/KeyCap.tsx';
import SettingsGroup from '@digi/workbench-core/ui/settings/SettingsGroup.tsx';
import { shortcutGroups } from './shortcut-list';
import './keyboard-shortcuts.css';

export default function KeyboardShortcuts(props: { platform: Platform }) {
  return (
    <SettingsGroup id="settings-shortcuts" title="Keyboard shortcuts">
      <For each={shortcutGroups(props.platform)}>
        {(group) => (
          <div class="shortcut-group">
            <h3 class="shortcut-group-title">{group.title}</h3>
            <dl class="shortcut-list" aria-label={group.title}>
              <For each={group.rows}>
                {(row) => (
                  <div>
                    <dt>{row.label}</dt>
                    <dd>
                      <KeyCap keys={row.keys} />
                    </dd>
                  </div>
                )}
              </For>
            </dl>
          </div>
        )}
      </For>
    </SettingsGroup>
  );
}
