// New Workspace: the choices of a draft workspace in a small modal dialog (the native <dialog>), not in the menu. The draft logic is the
// workspace's; this only shows it, with the busy state and the error: the notice behind a modal dialog is inert.
import { For, Show, createEffect, createSignal, untrack } from 'solid-js';
import { createPortList } from '@digi/workbench-core/ui/transfer/port-list.ts';
import { targetLabel } from '@digi/workbench-core/transfer/target.ts';
import type { createWorkspace } from './workspace';
import './workspace-menu.css';

export default function WorkspaceDraftDialog(props: { workspace: ReturnType<typeof createWorkspace> }) {
  const s = untrack(() => props.workspace);
  let dialog: HTMLDialogElement | undefined;
  // the kind comes first: an emulator workspace (a firmware and a card) or one for a device on a port
  const [kind, setKind] = createSignal<'emulator' | 'hardware'>('emulator');
  const [chosen, setChosen] = createSignal<string>();
  const { ports, rescanButton } = createPortList({});
  const port = () => {
    const picked = chosen();
    return picked !== undefined && ports().includes(picked) ? picked : ports()[0];
  };
  createEffect(() => {
    if (!dialog) return;
    if (s.draft() && !dialog.open) {
      setKind('emulator');
      dialog.showModal();
    } else if (!s.draft() && dialog.open) dialog.close();
  });
  return (
    <dialog
      ref={dialog}
      class="workspace-draft"
      aria-labelledby="workspace-draft-title"
      onCancel={(e) => {
        // Escape: not while a command runs, the dialog is the only place its progress shows
        if (s.busy()) e.preventDefault();
        else s.dismissDraft();
      }}
    >
      <h3 id="workspace-draft-title">New Workspace</h3>
      <fieldset class="workspace-kind" disabled={s.busy()}>
        <legend>Kind</legend>
        <label>
          <input
            type="radio"
            name="workspace-kind"
            checked={kind() === 'emulator'}
            onChange={() => setKind('emulator')}
          />
          Emulator
        </label>
        <label>
          <input
            type="radio"
            name="workspace-kind"
            checked={kind() === 'hardware'}
            onChange={() => setKind('hardware')}
          />
          Hardware
        </label>
      </fieldset>
      <p>
        {kind() === 'emulator'
          ? 'Choose firmware and a card. Or save the emulator card as a workspace.'
          : 'Choose the device. The workspace is for its model.'}
      </p>
      <label>
        Name <input value={s.name()} disabled={s.busy()} onInput={(e) => s.setName(e.currentTarget.value)} />
      </label>
      <Show when={s.busy()}>
        <div class="workspace-notice" role="status">
          <span class="spinner" aria-hidden="true" />
          {s.job()?.label}
          <Show when={s.job()?.detail}> · {s.job()?.detail}</Show>
          <Show when={s.job()?.progress !== undefined}> {Math.round((s.job()?.progress ?? 0) * 100)}%</Show>
        </div>
      </Show>
      <Show when={!s.busy() && s.error()}>
        <div class="workspace-notice error" role="alert">
          {s.error()?.message}
        </div>
      </Show>
      <Show when={kind() === 'hardware'}>
        <Show when={ports().length > 0} fallback={<p role="status">No hardware connected.</p>}>
          <label>
            Device{' '}
            <select value={port()} disabled={s.busy()} onChange={(e) => setChosen(e.currentTarget.value)}>
              <For each={ports()}>
                {(name) => <option value={name}>{targetLabel({ kind: 'midi', port: name })}</option>}
              </For>
            </select>
          </label>
        </Show>
      </Show>
      <div class="workspace-actions">
        <Show
          when={kind() === 'emulator'}
          fallback={
            <>
              <button
                type="button"
                disabled={s.disabled() || !port()}
                onClick={() => void s.createHardware(port()!, 'folder')}
              >
                Create…
              </button>
              <button
                type="button"
                disabled={s.disabled() || !port()}
                onClick={() => void s.createHardware(port()!, 'slot')}
              >
                Use Without Saving
              </button>
              <button type="button" disabled={s.busy()} onClick={() => void rescanButton()}>
                Rescan Devices
              </button>
            </>
          }
        >
          <button type="button" disabled={s.disabled()} onClick={() => void s.create('image')}>
            Use Card Image…
          </button>
          <button type="button" disabled={s.disabled()} onClick={() => void s.create('folder')}>
            Use +Drive Folder…
          </button>
        </Show>
        <button type="button" disabled={s.busy()} onClick={() => s.dismissDraft()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}
