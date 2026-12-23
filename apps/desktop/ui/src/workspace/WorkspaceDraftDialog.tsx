// New Workspace: the choices of a draft workspace in a small modal dialog (the native <dialog>), not in the menu. The draft logic is the
// workspace's; this only shows it, with the busy state and its own error line (a notice behind a modal dialog would be inert).
import { For, Show, createEffect, createSignal, untrack } from 'solid-js';
import { createPortList } from '@digi/workbench-core/ui/transfer/port-list.ts';
import { targetLabel } from '@digi/workbench-core/transfer/target.ts';
import type { WorkspaceSession } from '../session/session';
import './workspace-menu.css';

const DEFAULT_NAME = 'Untitled Workspace';

export default function WorkspaceDraftDialog(props: { workspace: WorkspaceSession }) {
  const s = untrack(() => props.workspace);
  let dialog: HTMLDialogElement | undefined;
  // the kind comes first: an emulator workspace (a firmware and a card) or one for a device on a port
  const [kind, setKind] = createSignal<'emulator' | 'hardware'>('emulator');
  // the name of the new workspace: this dialog's own, never the open workspace's
  const [newName, setNewName] = createSignal(DEFAULT_NAME);
  const [chosen, setChosen] = createSignal<string>();
  // the firmware the new card is built for: the app's current file until the user picks another one here
  const [picked, setPicked] = createSignal<string>();
  const firmwarePath = () => picked() ?? s.firmwarePath();
  const fileName = (path: string) => path.split(/[\\/]/).pop() || path;
  /** The firmware to build for. Without one the button asks first, and creates only when a file was chosen. */
  const firmwareOrAsk = async () => {
    const path = firmwarePath();
    if (path) return path;
    const chosenPath = await s.chooseFirmware();
    if (chosenPath) setPicked(chosenPath);
    return chosenPath ?? undefined;
  };
  const createEmulator = async (saveTo: 'folder' | 'slot') => {
    const path = await firmwareOrAsk();
    if (path) s.answerDraft({ kind: 'emulator', firmware: path, saveTo, name: newName() });
  };
  // Create answers the question the New command asked; the command plans again then, and refuses if a job holds the workspace by now
  const creating = () => s.busy();
  const { ports, rescanButton } = createPortList({});
  const port = () => {
    const picked = chosen();
    return picked !== undefined && ports().includes(picked) ? picked : ports()[0];
  };
  createEffect(() => {
    if (!dialog) return;
    if (s.draft() && !dialog.open) {
      setKind('emulator');
      setNewName(DEFAULT_NAME);
      setPicked(undefined);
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
          ? 'A new card for the firmware below.'
          : 'Choose the device. The workspace is for its model.'}
      </p>
      <label>
        Name <input value={newName()} disabled={s.busy()} onInput={(e) => setNewName(e.currentTarget.value)} />
      </label>
      <Show when={kind() === 'emulator'}>
        <div class="workspace-firmware">
          <span class="workspace-firmware-label">Firmware</span>
          <span class="workspace-firmware-name" title={firmwarePath()}>
            {firmwarePath() ? fileName(firmwarePath()!) : 'None chosen'}
          </span>
          <button
            type="button"
            disabled={s.busy()}
            onClick={() =>
              void s.chooseFirmware().then((path) => {
                if (path) setPicked(path);
              })
            }
          >
            Change…
          </button>
        </div>
      </Show>
      <Show when={s.draftError()}>
        {(text) => (
          <p class="workspace-error" role="alert">
            {text()}
          </p>
        )}
      </Show>
      <Show when={s.busy()}>
        <div class="workspace-notice" role="status">
          <span class="spinner" aria-hidden="true" />
          {s.job()?.label}
          <Show when={s.job()?.detail}> · {s.job()?.detail}</Show>
          <Show when={s.job()?.progress !== undefined}> {Math.round((s.job()?.progress ?? 0) * 100)}%</Show>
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
                disabled={creating() || !port()}
                onClick={() => s.answerDraft({ kind: 'hardware', port: port()!, saveTo: 'folder', name: newName() })}
              >
                Create…
              </button>
              <button
                type="button"
                disabled={creating() || !port()}
                onClick={() => s.answerDraft({ kind: 'hardware', port: port()!, saveTo: 'slot', name: newName() })}
              >
                Use Without Saving
              </button>
              <button type="button" disabled={s.busy()} onClick={() => void rescanButton()}>
                Rescan Devices
              </button>
            </>
          }
        >
          <button type="button" class="primary" disabled={creating()} onClick={() => void createEmulator('folder')}>
            Create…
          </button>
          <button type="button" disabled={creating()} onClick={() => void createEmulator('slot')}>
            Use Without Saving
          </button>
        </Show>
        <button type="button" disabled={s.busy()} onClick={() => s.dismissDraft()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}
