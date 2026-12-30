import { For, Show } from 'solid-js';
import type { createWorkspaceConfirm } from './workspace-confirm';

export default function WorkspaceConfirm(props: { confirm: ReturnType<typeof createWorkspaceConfirm> }) {
  return (
    <Show when={props.confirm.question()}>
      {(q) => (
        <div class="workspace-confirm" role="alertdialog" aria-label="Confirm">
          <p>{q().message}</p>
          <div class="workspace-actions">
            <For each={q().choices}>
              {(choice) => (
                <button type="button" class="btn sm" onClick={() => q().answer(choice.value)}>
                  {choice.label}
                </button>
              )}
            </For>
            {/* the answer that stays: the primary one, on the right */}
            <button
              type="button"
              class="btn sm primary"
              ref={(button) => q().stay && queueMicrotask(() => button.focus())}
              onClick={() => q().answer()}
            >
              {q().stay ?? 'Cancel'}
            </button>
          </div>
        </div>
      )}
    </Show>
  );
}
