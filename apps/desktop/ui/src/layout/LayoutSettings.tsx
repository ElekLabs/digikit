// Settings › Layout: the pane toggles and the two layout commands (commands/command-table.ts), for every platform (macOS has them in the View
// menu as well). Each is the router's: its state and its click.
import { For } from 'solid-js';
import { Button, SettingRow, SettingsGroup, Switch } from '@digi/module-ui/ui';
import type { Platform } from '@digi/workbench-core/platform.ts';
import KeyCap from '@digi/workbench-core/ui/components/KeyCap.tsx';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { CommandRouter } from '../commands/command-router';
import { idsOf, labelOf, specOf } from '../commands/command-table';

export default function LayoutSettings(props: { platform: Platform; router: CommandRouter }) {
  return (
    <SettingsGroup
      id="settings-layout"
      title="Layout"
      note="Each workspace saves its dock and inspector. New workspaces start with the default layout."
      footer={
        <>
          <Button onClick={() => props.router.run('reset-layout')}>{labelOf('reset-layout')}</Button>
          <Button onClick={() => props.router.run('use-layout-default')}>{labelOf('use-layout-default')}</Button>
        </>
      }
    >
      <For each={idsOf('pane')}>
        {(id) => (
          <SettingRow label={labelOf(id)}>
            <KeyCap keys={formatShortcut(specOf(id).accelerator ?? '', props.platform)} />
            <Switch checked={props.router.state(id).checked ?? false} onChange={() => props.router.run(id)} />
          </SettingRow>
        )}
      </For>
    </SettingsGroup>
  );
}
