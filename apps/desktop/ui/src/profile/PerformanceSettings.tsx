// Settings › Performance: the PGO profile the running emulator was built with (pgo-warning.ts reads it from the build).
import { Show } from 'solid-js';
import { Button, ErrorLine, SettingRow, SettingsGroup, SettingsMessage, StatusChip } from '@digi/module-ui/ui';
import { copyToClipboard } from '@digi/workbench-core/clipboard.ts';
import FilePath from '@digi/workbench-core/ui/components/FilePath.tsx';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import PgoTrainingSetting from '../PgoTrainingSetting';
import { pgoState, type BuildInfo } from '../emulator/pgo-warning';

export default function PerformanceSettings(props: {
  host: Pick<Host, 'shell' | 'pgo'>;
  platform: Platform;
  buildInfo: BuildInfo | undefined;
}) {
  const state = () => pgoState(props.buildInfo);
  return (
    <SettingsGroup id="settings-performance" title="Performance">
      <SettingRow
        as="div"
        label={
          <>
            PGO profile
            <StatusChip tone={state().invalid ? 'warn' : state().kind === 'ok' ? 'ok' : 'neutral'}>
              {state().kind === 'ok' ? 'Valid' : state().invalid ? 'Not Valid' : 'Unknown'}
            </StatusChip>
          </>
        }
        description={
          <>
            <div>{state().summary}</div>
            <Show when={state().profile}>
              {(path) => (
                <FilePath
                  path={path()}
                  platform={props.platform}
                  reveal={props.host.shell.revealPath}
                  testId="pgo-profile"
                />
              )}
            </Show>
          </>
        }
      >
        <Show when={state().invalid}>
          <Button onClick={() => void copyToClipboard(state().command)}>Copy Command</Button>
        </Show>
      </SettingRow>
      <PgoTrainingSetting host={props.host} />
      <Show when={state().invalid}>
        <SettingsMessage>
          <ErrorLine message={state().fix} detail={state().reason || undefined} />
        </SettingsMessage>
      </Show>
    </SettingsGroup>
  );
}
