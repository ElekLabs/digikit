import { Show } from 'solid-js';
import type { createSessionConfirm } from './session-confirm';

export default function SessionConfirm(props: { confirm: ReturnType<typeof createSessionConfirm> }) {
  return (
    <Show when={props.confirm.question()}>
      {(q) => (
        <div class="session-confirm" role="alertdialog" aria-label="Confirm">
          <p>{q().message}</p>
          <div class="session-actions">
            <button class="danger" onClick={() => q().answer(true)}>
              Continue
            </button>
            <button onClick={() => q().answer(false)}>Cancel</button>
          </div>
        </div>
      )}
    </Show>
  );
}
