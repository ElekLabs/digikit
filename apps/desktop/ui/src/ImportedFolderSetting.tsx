import { Show, createResource, createSignal } from 'solid-js';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { Platform } from '@digi/workbench-core/platform.ts';
import ErrorLine from '@digi/workbench-core/ui/settings/ErrorLine.tsx';
import PathText from '@digi/workbench-core/ui/settings/PathText.tsx';
import SettingRow from '@digi/workbench-core/ui/settings/SettingRow.tsx';
import SettingsGroup from '@digi/workbench-core/ui/settings/SettingsGroup.tsx';
import StatusChip from '@digi/workbench-core/ui/settings/StatusChip.tsx';
import { chooseImportedFolder, useDefaultImportedFolder } from './imported-folder-core';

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
      setError(e instanceof Error ? e.message : String(e));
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
            <button type="button" class="set-btn" onClick={() => void run(() => useDefaultImportedFolder(props.host))}>
              Use Default Folder
            </button>
          </Show>
          <button type="button" class="set-btn" onClick={() => void run(() => chooseImportedFolder(props.host))}>
            Choose Folder…
          </button>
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
              <PathText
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
        <div class="set-row">
          <ErrorLine message="The folder could not be changed." detail={error()} />
        </div>
      </Show>
    </SettingsGroup>
  );
}
