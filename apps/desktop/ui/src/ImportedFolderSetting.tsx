import { Show, createResource, createSignal } from 'solid-js';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { chooseImportedFolder, folderLabel, useDefaultImportedFolder } from './imported-folder-core';

/** The Settings section for the folder of imported modules: the `.dkmod` and `.dkm` files added in Transfer are kept there. */
export default function ImportedFolderSetting(props: { host: Pick<Host, 'fs' | 'imported'> }) {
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
    <section aria-label="Imported modules">
      <h3>Imported modules</h3>
      <p>Module files you add on Transfer are kept in this folder.</p>
      <Show when={current()} fallback={<p>{folder.error ? String(folder.error) : 'Reading the folder'}</p>}>
        {(f) => (
          <p>
            <code data-testid="imported-folder">{folderLabel(f())}</code>
          </p>
        )}
      </Show>
      <button type="button" onClick={() => void run(() => chooseImportedFolder(props.host))}>
        Choose Folder
      </button>
      <Show when={current()?.custom}>
        <button type="button" onClick={() => void run(() => useDefaultImportedFolder(props.host))}>
          Use Default Folder
        </button>
      </Show>
      <Show when={error()}>
        <p role="alert">{error()}</p>
      </Show>
    </section>
  );
}
