// A failed workspace start the user can act on, and the offer of a recovery copy, as slim strips above the stage: the message, its action and a
// dismiss button. Progress is the status bar's and notes are its last-event text; other failures are in the Log.
import { Show, untrack } from 'solid-js';
import type { createWorkspace } from './workspace';
import './workspace-menu.css';

export default function WorkspaceNotice(props: { workspace: ReturnType<typeof createWorkspace>; onShowLog(): void }) {
  const s = untrack(() => props.workspace);
  return (
    <>
      <Show when={s.recovered()}>
        <div class="workspace-notice" role="status">
          This workspace has unsaved changes from last time.
          <span class="spacer" />
          <button type="button" disabled={s.disabled()} onClick={() => void s.restoreRecovery()}>
            Restore Unsaved Changes
          </button>
          <button type="button" onClick={() => void s.discardRecovery()}>
            Discard
          </button>
        </div>
      </Show>
      <Show when={s.coldNote()}>
        {(text) => (
          <div class="workspace-notice" role="status">
            {text()}
            <span class="spacer" />
            <button type="button" aria-label="Dismiss" onClick={s.dismissColdNote}>
              ×
            </button>
          </div>
        )}
      </Show>
      <Show when={s.error()}>
        {(failure) => (
          <div class="workspace-notice error" role="alert">
            {failure().message}
            <span class="spacer" />
            <Show when={failure().action === 'locate-firmware'}>
              <button type="button" disabled={s.disabled()} onClick={() => void s.locate()}>
                Locate Firmware…
              </button>
            </Show>
            <Show when={failure().action === 'use-current-firmware'}>
              <button type="button" disabled={s.disabled()} onClick={() => void s.useCurrentFirmware()}>
                Use Current Firmware
              </button>
            </Show>
            <button type="button" onClick={props.onShowLog}>
              Show Log
            </button>
            <button type="button" aria-label="Dismiss" onClick={s.dismissError}>
              ×
            </button>
          </div>
        )}
      </Show>
    </>
  );
}
