// One notice as a slim strip above the stage: its text, its actions, Copy on an error, and a dismiss button. The notices are the owner's
// (notices.ts); progress is the status bar's.
import { For, Show } from 'solid-js';
import CopyErrorButton from '@digi/workbench-core/ui/components/CopyErrorButton.tsx';
import type { Notice as NoticeData, Notices } from './notices';
import './notice.css';

export function Notice(props: {
  notice: NoticeData;
  onDismiss(): void;
  toggle?: { label: string; title: string; run(): void };
}) {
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
      <Show when={props.toggle}>
        {(toggle) => (
          <button type="button" class="more" data-testid="notices-toggle" title={toggle().title} onClick={toggle().run}>
            {toggle().label}
          </button>
        )}
      </Show>
      <Show when={props.notice.tone === 'error'}>
        <CopyErrorButton class="tb" text={props.notice.text} />
      </Show>
      <Show when={!props.notice.sticky}>
        <button type="button" class="dismiss" aria-label="Dismiss" onClick={props.onDismiss}>
          ×
        </button>
      </Show>
    </div>
  );
}

/**
 * The notices strip: in the page's flow under the title bar, so menus and the dock's drawer stack over it normally. It is one row; the "+N" of
 * that row opens the rest in place (the page below moves down, the device does not resize), and "Less" on the first row closes them.
 */
export default function Notices(props: { notices: Notices }) {
  const toggle = (index: number) => {
    const { notices } = props;
    if (index !== 0) return undefined;
    if (notices.expanded()) return { label: 'Less', title: 'Show one notice', run: notices.collapse };
    const hidden = notices.hidden();
    return hidden > 0 ? { label: `+${hidden}`, title: `Show ${hidden} more`, run: notices.expand } : undefined;
  };
  return (
    <Show when={props.notices.rows().length > 0}>
      <div class="notices" data-testid="notices">
        <For each={props.notices.rows()}>
          {(notice, index) => (
            <Notice notice={notice} toggle={toggle(index())} onDismiss={() => props.notices.dismiss(notice.id)} />
          )}
        </For>
      </div>
    </Show>
  );
}
