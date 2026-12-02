import { Show } from 'solid-js';
import type { createWorkspaceConfirm } from './workspace-confirm';

export default function WorkspaceConfirm(props: { confirm: ReturnType<typeof createWorkspaceConfirm> }) {
  return (
    <Show when={props.confirm.question()}>
      {(q) => (
        <div class="workspace-confirm" role="alertdialog" aria-label="Confirm">
          <p>{q().message}</p>
          <div class="workspace-actions">
            <button class="danger" onClick={() => q().answer(true)}>
              {q().action}
            </button>
            <button onClick={() => q().answer(false)}>Cancel</button>
          </div>
        </div>
      )}
    </Show>
  );
}
