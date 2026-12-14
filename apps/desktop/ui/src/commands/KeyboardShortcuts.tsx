// Settings › Keyboard shortcuts: the shortcut table as a read-only list, for every platform. Label on the left, the key caps on the right.
import { For } from 'solid-js';
import { SettingRow, SettingsGroup, Switch } from '@digi/module-ui/ui';
import type { Platform } from '@digi/workbench-core/platform.ts';
import KeyCap from '@digi/workbench-core/ui/components/KeyCap.tsx';
import { shortcutGroups } from './shortcut-list';
import './keyboard-shortcuts.css';

export default function KeyboardShortcuts(props: {
  platform: Platform;
  hints: { enabled(): boolean; choose(on: boolean): void };
}) {
  return (
    <SettingsGroup id="settings-shortcuts" title="Keyboard shortcuts">
      <SettingRow
        label="Show shortcut hints"
        description={`Hold ${props.platform === 'macos' ? '⌘' : 'Ctrl'} to show the shortcuts of the controls on screen.`}
      >
        <Switch checked={props.hints.enabled()} onChange={(event) => props.hints.choose(event.currentTarget.checked)} />
      </SettingRow>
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
