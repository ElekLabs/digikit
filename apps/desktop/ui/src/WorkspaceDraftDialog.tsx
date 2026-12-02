// New Workspace: the choices of a draft workspace in a small modal dialog (the native <dialog>), not in the menu. The draft logic is the
// workspace's; this only shows it, with the busy state and the error: the notice behind a modal dialog is inert.
import { Show, createEffect, untrack } from 'solid-js';
import type { createWorkspace } from './workspace';
import './workspace-menu.css';

export default function WorkspaceDraftDialog(props: { workspace: ReturnType<typeof createWorkspace> }) {
  const s = untrack(() => props.workspace);
  let dialog: HTMLDialogElement | undefined;
  createEffect(() => {
    if (!dialog) return;
    if (s.draft() && !dialog.open) dialog.showModal();
    else if (!s.draft() && dialog.open) dialog.close();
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
      <p>Choose firmware and a card. Or save the emulator card as a workspace.</p>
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
      <div class="workspace-actions">
        <button type="button" disabled={s.disabled()} onClick={() => void s.create('image')}>
          Use Card Image…
        </button>
        <button type="button" disabled={s.disabled()} onClick={() => void s.create('folder')}>
          Use +Drive Folder…
        </button>
        <button type="button" disabled={s.busy()} onClick={() => s.dismissDraft()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}
