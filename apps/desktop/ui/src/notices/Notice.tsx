// One notice as a slim strip above the stage: its text, its actions, Copy on an error, and a dismiss button. The notices are the owner's
// (notices.ts); progress is the status bar's.
import { For, Show } from 'solid-js';
import CopyErrorButton from '@digi/workbench-core/ui/components/CopyErrorButton.tsx';
import type { Notice as NoticeData, Notices } from './notices';
import './notice.css';

export function Notice(props: { notice: NoticeData; onDismiss(): void }) {
  return (
    <div
      class="notice"
      data-testid="notice"
      classList={{ [props.notice.tone]: true }}
      role={props.notice.tone === 'error' ? 'alert' : 'status'}
    >
      <span class="text">{props.notice.text}</span>
      <For each={props.notice.actions}>
        {(action) => (
          <button type="button" disabled={action.disabled?.()} onClick={action.run}>
            {action.label}
          </button>
        )}
      </For>
      <Show when={props.notice.tone === 'error'}>
        <CopyErrorButton class="tb" text={props.notice.text} />
      </Show>
      <button type="button" class="dismiss" aria-label="Dismiss" onClick={props.onDismiss}>
        ×
      </button>
    </div>
  );
}

/** The notices strip: in the page's flow under the title bar, so menus and the dock's drawer stack over it normally. */
export default function Notices(props: { notices: Notices }) {
  return (
    <Show when={props.notices.list().length > 0}>
      <div class="notices" data-testid="notices">
        <For each={props.notices.list()}>
          {(notice) => <Notice notice={notice} onDismiss={() => props.notices.dismiss(notice.id)} />}
        </For>
      </div>
    </Show>
  );
}
