// Settings › Layout: the pane toggles and the two View commands (view-commands.ts), for every platform (macOS has them in the View menu as well).
import { For } from 'solid-js';
import { Button, SettingRow, SettingsGroup, Switch } from '@digi/module-ui/ui';
import { formatShortcut } from '@digi/workbench-core/ui/menu/format-shortcut.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import KeyCap from '@digi/workbench-core/ui/components/KeyCap.tsx';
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
    <SettingsGroup
      id="settings-layout"
      title="Layout"
      note="Each workspace saves its dock and inspector. New workspaces start with the default layout."
      footer={
        <>
          <Button onClick={props.reset}>{viewCommands['reset-layout'].label}</Button>
          <Button onClick={props.use}>{viewCommands['use-layout-default'].label}</Button>
        </>
      }
    >
      <For each={Object.entries(paneCommands) as [PaneCommandId, (typeof paneCommands)[PaneCommandId]][]}>
        {([id, spec]) => (
          <SettingRow label={spec.label}>
            <KeyCap keys={formatShortcut(spec.accelerator, props.platform)} />
            <Switch checked={props.panes[id]} onChange={() => props.toggle(id)} />
          </SettingRow>
        )}
      </For>
    </SettingsGroup>
  );
}
