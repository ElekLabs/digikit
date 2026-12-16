import { Show, createResource, createSignal } from 'solid-js';
import { Button, ErrorLine, SettingRow, SettingsGroup, SettingsMessage, StatusChip } from '@digi/module-ui/ui';
import FilePath from '@digi/workbench-core/ui/components/FilePath.tsx';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import { chooseImportedFolder, useDefaultImportedFolder } from './imported-folder-core';
import { errorText } from '@digi/error-text';

/** The Settings section for the folder of imported modules: the `.dkmod` and `.dkm` files added in Transfer are kept there. */
export default function ImportedFolderSetting(props: {
  host: Pick<Host, 'fs' | 'imported' | 'shell'>;
  platform: Platform;
}) {
  const [folder, { mutate }] = createResource(() => props.host.imported.folder());
  // read only once it has a value: reading a pending resource suspends the root and shows the boot screen
  const current = () => settled(folder);
  const [error, setError] = createSignal('');
  const run = async (action: () => Promise<Awaited<ReturnType<typeof useDefaultImportedFolder>> | null>) => {
    setError('');
    try {
      const next = await action();
      if (next) mutate(next);
    } catch (e) {
      setError(errorText(e));
    }
  };
  return (
    <SettingsGroup
      id="settings-imported"
      title="Imported modules"
      note="Module files you add on Transfer are kept in this folder."
      footer={
        <>
          <Show when={current()?.custom}>
            <Button onClick={() => void run(() => useDefaultImportedFolder(props.host))}>Use Default Folder</Button>
          </Show>
          <Button onClick={() => void run(() => chooseImportedFolder(props.host))}>Choose Folder…</Button>
        </>
      }
    >
      <SettingRow
        as="div"
        label={
          <>
            Folder
            <Show when={current()}>
              {(f) => <StatusChip tone="neutral">{f().custom ? 'Custom' : 'Default'}</StatusChip>}
            </Show>
          </>
        }
        description={
          <Show when={current()} fallback={<span>{folder.error ? String(folder.error) : 'Reading the folder'}</span>}>
            {(f) => (
              <FilePath
                path={f().path}
                platform={props.platform}
                reveal={props.host.shell.revealPath}
                testId="imported-folder"
              />
            )}
          </Show>
        }
      />
      <Show when={error()}>
        <SettingsMessage>
          <ErrorLine message="The folder could not be changed." detail={error()} />
        </SettingsMessage>
      </Show>
    </SettingsGroup>
  );
}
